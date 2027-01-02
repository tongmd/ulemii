package dev.ulemii.android;

import android.annotation.SuppressLint;
import android.content.Context;
import android.content.res.AssetManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.util.Base64;
import com.google.ai.edge.litertlm.Backend;
import com.google.ai.edge.litertlm.Content;
import com.google.ai.edge.litertlm.Contents;
import com.google.ai.edge.litertlm.Conversation;
import com.google.ai.edge.litertlm.ConversationConfig;
import com.google.ai.edge.litertlm.Engine;
import com.google.ai.edge.litertlm.EngineConfig;
import com.google.ai.edge.litertlm.Message;
import com.google.ai.edge.litertlm.SamplerConfig;
import com.google.ai.edge.litertlm.ThinkingConfig;
import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collections;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * In-APK bundled Gemma 4 E2B multimodal (Audio + Text) LiteRT-LM engine and 16 kHz PCM WAV recorder.
 * Exposes an authenticated 127.0.0.1 loopback bridge to the embedded Rust Ulemii server.
 */
final class GemmaEdgeEngine {
    private static final String ASSET_DIR = "edge";
    private static final String MANIFEST_PATH = "edge/manifest.json";
    private static final String DEFAULT_MODEL_FILE = "gemma-4-E2B-it.litertlm";
    private static final int SAMPLE_RATE = 16000;
    private static final int MAX_RECORD_SECONDS = 90;
    private static final int MAX_HTTP_BODY_BYTES = 20 * 1024 * 1024;

    private static final Object INIT_LOCK = new Object();
    private static final Object INFER_LOCK = new Object();
    private static final Object AUDIO_LOCK = new Object();

    private static final ExecutorService HTTP_POOL = Executors.newCachedThreadPool(r -> {
        Thread t = new Thread(r, "ulemii-gemma-http");
        t.setDaemon(true);
        return t;
    });

    private static volatile int serverPort;
    private static volatile String bearerToken;
    private static volatile Context appContext;

    private static volatile boolean bundledPresent;
    private static volatile boolean unpacking;
    private static volatile boolean engineReady;
    private static volatile long downloadedBytes;
    private static volatile long totalBytes;
    private static volatile String backendName = "";
    private static volatile String lastError = "";
    private static volatile Engine engine;
    private static volatile Thread warmupThread;

    // Active 16 kHz mono 16-bit PCM microphone session
    private static volatile AudioRecord activeRecorder;
    private static volatile Thread recordThread;
    private static volatile boolean recordingFlag;
    private static ByteArrayOutputStream recordedPcm;
    private static long recordStartedAtMs;

    private GemmaEdgeEngine() {}

    static synchronized String ensureStarted(Context context, String token) {
        if (context == null || token == null || token.isEmpty()) return "";
        appContext = context.getApplicationContext();
        bearerToken = token;
        inspectBundledAssets(appContext);
        if (serverPort <= 0) {
            try {
                ServerSocket server = new ServerSocket(0, 16, InetAddress.getByName("127.0.0.1"));
                serverPort = server.getLocalPort();
                Thread acceptThread = new Thread(() -> acceptLoop(server), "ulemii-gemma-accept");
                acceptThread.setDaemon(true);
                acceptThread.start();
            } catch (IOException err) {
                lastError = "Loopback bridge error: " + err.getMessage();
                return "";
            }
        }
        if (bundledPresent && !engineReady) {
            triggerWarmupAsync();
        }
        return "http://127.0.0.1:" + serverPort;
    }

    static boolean isBundled() {
        return bundledPresent;
    }

    static boolean isReady() {
        return engineReady;
    }

    private static final class AssetPlan {
        final String fileName;
        final long expectedBytes;
        final List<String> chunks;

        AssetPlan(String fileName, long expectedBytes, List<String> chunks) {
            this.fileName = fileName;
            this.expectedBytes = expectedBytes;
            this.chunks = chunks;
        }
    }

    private static AssetPlan readAssetPlan(Context ctx) {
        AssetManager assets = ctx.getAssets();
        try (InputStream in = assets.open(MANIFEST_PATH)) {
            String raw = new String(readAllBytesBounded(in, 65536), StandardCharsets.UTF_8);
            JSONObject obj = new JSONObject(raw);
            String file = obj.optString("file", DEFAULT_MODEL_FILE);
            long expected = obj.optLong("total_bytes", 0L);
            JSONArray arr = obj.optJSONArray("chunks");
            List<String> chunks = new ArrayList<>();
            if (arr != null) {
                for (int i = 0; i < arr.length(); i++) {
                    String c = arr.optString(i, "").trim();
                    if (!c.isEmpty()) chunks.add(ASSET_DIR + "/" + c);
                }
            }
            if (!chunks.isEmpty()) {
                return new AssetPlan(file, expected, chunks);
            }
        } catch (IOException | JSONException ignored) {
        }
        try {
            String[] names = assets.list(ASSET_DIR);
            if (names != null) {
                for (String name : names) {
                    if (DEFAULT_MODEL_FILE.equals(name)) {
                        return new AssetPlan(
                            DEFAULT_MODEL_FILE,
                            0L,
                            Collections.singletonList(ASSET_DIR + "/" + DEFAULT_MODEL_FILE));
                    }
                }
            }
        } catch (IOException ignored) {
        }
        return null;
    }

    private static File targetModelFile(Context ctx, String fileName) {
        File dir = new File(ctx.getNoBackupFilesDir(), "edge");
        if (!dir.exists()) {
            //noinspection ResultOfMethodCallIgnored
            dir.mkdirs();
        }
        return new File(dir, fileName);
    }

    private static void inspectBundledAssets(Context ctx) {
        AssetPlan plan = readAssetPlan(ctx);
        File existing = targetModelFile(ctx, plan != null ? plan.fileName : DEFAULT_MODEL_FILE);
        if (plan != null) {
            bundledPresent = true;
            if (plan.expectedBytes > 0) totalBytes = plan.expectedBytes;
            if (existing.isFile() && (plan.expectedBytes <= 0 || existing.length() == plan.expectedBytes)) {
                downloadedBytes = existing.length();
                if (totalBytes <= 0) totalBytes = downloadedBytes;
            }
        } else if (existing.isFile() && existing.length() > 32L * 1024 * 1024) {
            bundledPresent = true;
            downloadedBytes = existing.length();
            totalBytes = existing.length();
        }
    }

    private static void triggerWarmupAsync() {
        synchronized (INIT_LOCK) {
            if (engineReady || (warmupThread != null && warmupThread.isAlive())) return;
            warmupThread = new Thread(GemmaEdgeEngine::ensureEngineLoaded, "ulemii-gemma-warmup");
            warmupThread.setDaemon(true);
            warmupThread.start();
        }
    }

    private static Engine ensureEngineLoaded() {
        Engine existing = engine;
        if (existing != null && engineReady) return existing;
        synchronized (INIT_LOCK) {
            if (engine != null && engineReady) return engine;
            Context ctx = appContext;
            if (ctx == null) {
                lastError = "Application context unavailable";
                return null;
            }
            AssetPlan plan = readAssetPlan(ctx);
            String fileName = plan != null ? plan.fileName : DEFAULT_MODEL_FILE;
            File modelFile = targetModelFile(ctx, fileName);
            boolean readyOnDisk = modelFile.isFile()
                && (plan == null || plan.expectedBytes <= 0 || modelFile.length() == plan.expectedBytes)
                && modelFile.length() > 16L * 1024 * 1024;

            if (!readyOnDisk) {
                if (plan == null || plan.chunks.isEmpty()) {
                    lastError = "Gemma 4 E2B asset bundle not present in APK";
                    return null;
                }
                unpacking = true;
                lastError = "";
                downloadedBytes = 0L;
                if (plan.expectedBytes > 0) totalBytes = plan.expectedBytes;
                File tempFile = new File(modelFile.getParentFile(), fileName + ".tmp");
                byte[] buffer = new byte[256 * 1024];
                try (FileOutputStream out = new FileOutputStream(tempFile)) {
                    AssetManager assets = ctx.getAssets();
                    long written = 0L;
                    for (String chunkPath : plan.chunks) {
                        try (InputStream rawIn = assets.open(chunkPath, AssetManager.ACCESS_STREAMING);
                             BufferedInputStream in = new BufferedInputStream(rawIn, buffer.length)) {
                            int n;
                            while ((n = in.read(buffer)) != -1) {
                                out.write(buffer, 0, n);
                                written += n;
                                downloadedBytes = written;
                            }
                        }
                    }
                    out.getFD().sync();
                    if (plan.expectedBytes > 0 && written != plan.expectedBytes) {
                        throw new IOException("Unpacked size mismatch: " + written + " != " + plan.expectedBytes);
                    }
                    totalBytes = written;
                } catch (IOException err) {
                    //noinspection ResultOfMethodCallIgnored
                    tempFile.delete();
                    unpacking = false;
                    lastError = "Unpack failed: " + err.getMessage();
                    return null;
                }
                if (modelFile.exists() && !modelFile.delete()) {
                    //noinspection ResultOfMethodCallIgnored
                    tempFile.delete();
                    unpacking = false;
                    lastError = "Could not replace partial model file";
                    return null;
                }
                if (!tempFile.renameTo(modelFile)) {
                    unpacking = false;
                    lastError = "Could not finalize unpacked Gemma 4 file";
                    return null;
                }
                unpacking = false;
            } else {
                downloadedBytes = modelFile.length();
                totalBytes = modelFile.length();
            }

            File cacheDir = new File(ctx.getCacheDir(), "gemma4_litert");
            if (!cacheDir.exists()) {
                //noinspection ResultOfMethodCallIgnored
                cacheDir.mkdirs();
            }

            // Primary hardware-accelerated path: GPU LLM + CPU Conformer audio encoder
            try {
                EngineConfig gpuCfg = new EngineConfig(
                    modelFile.getAbsolutePath(),
                    new Backend.GPU(),
                    new Backend.GPU(),
                    new Backend.CPU(),
                    Integer.valueOf(4096),
                    Integer.valueOf(1),
                    cacheDir.getAbsolutePath()
                );
                Engine gpuEngine = new Engine(gpuCfg);
                gpuEngine.initialize();
                engine = gpuEngine;
                backendName = "LiteRT-LM GPU + Audio";
                engineReady = true;
                lastError = "";
                return gpuEngine;
            } catch (Throwable gpuErr) {
                // Fallback to multi-core ARM CPU + CPU audio encoder when OpenCL GPU is unavailable
                try {
                    EngineConfig cpuCfg = new EngineConfig(
                        modelFile.getAbsolutePath(),
                        new Backend.CPU(),
                        new Backend.CPU(),
                        new Backend.CPU(),
                        Integer.valueOf(4096),
                        Integer.valueOf(1),
                        cacheDir.getAbsolutePath()
                    );
                    Engine cpuEngine = new Engine(cpuCfg);
                    cpuEngine.initialize();
                    engine = cpuEngine;
                    backendName = "LiteRT-LM CPU + Audio";
                    engineReady = true;
                    lastError = "";
                    return cpuEngine;
                } catch (Throwable cpuErr) {
                    lastError = "LiteRT-LM init failed: " + cpuErr.getMessage();
                    engineReady = false;
                    return null;
                }
            }
        }
    }

    private static String runInference(
        String systemPrompt,
        String userPrompt,
        byte[] audioBytes,
        int maxTokens,
        boolean singleLine
    ) throws Exception {
        Engine activeEngine = ensureEngineLoaded();
        if (activeEngine == null) {
            throw new IllegalStateException(lastError.isEmpty() ? "Gemma 4 E2B not ready" : lastError);
        }
        int cappedTokens = Math.max(8, Math.min(maxTokens, 512));
        Contents sysContents = Contents.Companion.of(
            new Content.Text(systemPrompt == null || systemPrompt.isEmpty()
                ? "You are Ulemii running Gemma 4 E2B on-device."
                : systemPrompt)
        );
        ConversationConfig convCfg = new ConversationConfig(
            sysContents,
            Collections.emptyList(),
            Collections.emptyList(),
            new SamplerConfig(40, 0.92, 0.35, 0),
            false,
            Collections.emptyList(),
            Collections.emptyMap(),
            null,
            false,
            Integer.valueOf(cappedTokens),
            new ThinkingConfig(false, 0),
            false,
            Boolean.TRUE
        );
        Message userMsg;
        if (audioBytes != null && audioBytes.length > 0) {
            userMsg = Message.Companion.of(Arrays.asList(
                new Content.AudioBytes(audioBytes),
                new Content.Text(userPrompt == null ? "" : userPrompt)
            ));
        } else {
            userMsg = Message.Companion.of(userPrompt == null ? "" : userPrompt);
        }

        StringBuilder raw = new StringBuilder();
        synchronized (INFER_LOCK) {
            try (Conversation conv = activeEngine.createConversation(convCfg)) {
                Message reply = conv.sendMessage(
                    userMsg,
                    Collections.emptyMap(),
                    null,
                    null,
                    null,
                    Integer.valueOf(cappedTokens),
                    new ThinkingConfig(false, 0)
                );
                for (Content c : reply.getContents().getContents()) {
                    if (c instanceof Content.Text textPart) {
                        raw.append(textPart.getText());
                    }
                }
            }
        }
        return cleanModelText(raw.toString(), singleLine);
    }

    private static String cleanModelText(String raw, boolean singleLine) {
        String text = raw == null ? "" : raw.trim();
        int thoughtStart = text.indexOf("<|>thought");
        if (thoughtStart >= 0) {
            int thoughtEnd = text.indexOf("<|>", thoughtStart + 10);
            if (thoughtEnd >= 0) {
                text = text.substring(thoughtEnd + 3).trim();
            }
        }
        for (String stop : new String[]{"<end_of_turn>", "<eos>", "<|"}) {
            int idx = text.indexOf(stop);
            if (idx >= 0) {
                text = text.substring(0, idx).trim();
            }
        }
        if (singleLine) {
            int nl = text.indexOf('\n');
            if (nl >= 0) text = text.substring(0, nl).trim();
        }
        return text;
    }

    // =========================================================================
    // Native 16 kHz Mono 16-bit PCM WAV Microphone Recorder
    // =========================================================================

    @SuppressLint("MissingPermission")
    static void startRecording() throws IOException {
        synchronized (AUDIO_LOCK) {
            cancelRecordingLocked();
            int minBuf = AudioRecord.getMinBufferSize(
                SAMPLE_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT
            );
            if (minBuf <= 0) minBuf = SAMPLE_RATE * 2;
            int bufferBytes = Math.max(minBuf * 2, SAMPLE_RATE);
            AudioRecord recorder = new AudioRecord(
                MediaRecorder.AudioSource.MIC,
                SAMPLE_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,
                bufferBytes
            );
            if (recorder.getState() != AudioRecord.STATE_INITIALIZED) {
                recorder.release();
                throw new IOException("Microphone hardware unavailable");
            }
            ByteArrayOutputStream pcmOut = new ByteArrayOutputStream(SAMPLE_RATE * 2 * 8);
            recorder.startRecording();
            if (recorder.getRecordingState() != AudioRecord.RECORDSTATE_RECORDING) {
                recorder.release();
                throw new IOException("Could not start microphone capture");
            }
            activeRecorder = recorder;
            recordedPcm = pcmOut;
            recordingFlag = true;
            recordStartedAtMs = System.currentTimeMillis();
            int maxPcmBytes = SAMPLE_RATE * 2 * MAX_RECORD_SECONDS;

            Thread worker = new Thread(() -> {
                byte[] chunk = new byte[4096];
                while (recordingFlag) {
                    int n = recorder.read(chunk, 0, chunk.length);
                    if (n > 0) {
                        synchronized (pcmOut) {
                            if (pcmOut.size() + n <= maxPcmBytes) {
                                pcmOut.write(chunk, 0, n);
                            } else {
                                recordingFlag = false;
                            }
                        }
                    } else if (n < 0) {
                        break;
                    }
                }
            }, "ulemii-gemma-mic");
            worker.setDaemon(true);
            recordThread = worker;
            worker.start();
        }
    }

    static JSONObject stopRecording() throws IOException, JSONException {
        byte[] pcm;
        long elapsedMs;
        Thread worker;
        synchronized (AUDIO_LOCK) {
            AudioRecord recorder = activeRecorder;
            ByteArrayOutputStream pcmOut = recordedPcm;
            worker = recordThread;
            recordingFlag = false;
            activeRecorder = null;
            recordedPcm = null;
            recordThread = null;
            if (recorder == null || pcmOut == null) {
                throw new IOException("No active recording");
            }
            try {
                recorder.stop();
            } catch (RuntimeException ignored) {
            } finally {
                recorder.release();
            }
            elapsedMs = Math.max(120L, System.currentTimeMillis() - recordStartedAtMs);
            if (worker != null) {
                try {
                    worker.join(450);
                } catch (InterruptedException ignored) {
                    Thread.currentThread().interrupt();
                }
            }
            synchronized (pcmOut) {
                pcm = pcmOut.toByteArray();
            }
        }
        long durationMs = pcm.length > 0 ? Math.max(100L, (pcm.length * 1000L) / (SAMPLE_RATE * 2L)) : elapsedMs;
        byte[] wav = encodeWav16kMono(pcm);
        String b64 = Base64.encodeToString(wav, Base64.NO_WRAP);
        return new JSONObject()
            .put("audio_b64", b64)
            .put("mime", "audio/wav")
            .put("duration_ms", durationMs);
    }

    static void cancelRecording() {
        synchronized (AUDIO_LOCK) {
            cancelRecordingLocked();
        }
    }

    private static void cancelRecordingLocked() {
        recordingFlag = false;
        AudioRecord recorder = activeRecorder;
        Thread worker = recordThread;
        activeRecorder = null;
        recordedPcm = null;
        recordThread = null;
        if (recorder != null) {
            try {
                recorder.stop();
            } catch (RuntimeException ignored) {
            }
            try {
                recorder.release();
            } catch (RuntimeException ignored) {
            }
        }
        if (worker != null) {
            try {
                worker.join(150);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
        }
    }

    private static byte[] encodeWav16kMono(byte[] pcm) {
        int dataLen = pcm.length;
        ByteBuffer buf = ByteBuffer.allocate(44 + dataLen).order(ByteOrder.LITTLE_ENDIAN);
        buf.put((byte) 'R').put((byte) 'I').put((byte) 'F').put((byte) 'F');
        buf.putInt(36 + dataLen);
        buf.put((byte) 'W').put((byte) 'A').put((byte) 'V').put((byte) 'E');
        buf.put((byte) 'f').put((byte) 'm').put((byte) 't').put((byte) ' ');
        buf.putInt(16);
        buf.putShort((short) 1); // PCM
        buf.putShort((short) 1); // Mono
        buf.putInt(SAMPLE_RATE);
        buf.putInt(SAMPLE_RATE * 2);
        buf.putShort((short) 2);
        buf.putShort((short) 16);
        buf.put((byte) 'd').put((byte) 'a').put((byte) 't').put((byte) 'a');
        buf.putInt(dataLen);
        buf.put(pcm);
        return buf.array();
    }

    // =========================================================================
    // Loopback HTTP Bridge (`127.0.0.1:<port>`)
    // =========================================================================

    private static void acceptLoop(ServerSocket server) {
        while (!server.isClosed()) {
            try {
                Socket client = server.accept();
                client.setSoTimeout(120_000);
                HTTP_POOL.execute(() -> handleClient(client));
            } catch (IOException ignored) {
            }
        }
    }

    private static void handleClient(Socket socket) {
        try (Socket s = socket;
             InputStream in = new BufferedInputStream(s.getInputStream());
             OutputStream out = s.getOutputStream()) {
            String requestLine = readAsciiLine(in);
            if (requestLine == null || requestLine.isEmpty()) return;
            String[] parts = requestLine.split(" ");
            if (parts.length < 2) {
                writeJson(out, 400, new JSONObject().put("error", "Malformed request"));
                return;
            }
            String method = parts[0].toUpperCase(Locale.ROOT);
            String path = parts[1];
            int contentLen = 0;
            String authHeader = "";
            String line;
            while ((line = readAsciiLine(in)) != null && !line.isEmpty()) {
                int colon = line.indexOf(':');
                if (colon <= 0) continue;
                String name = line.substring(0, colon).trim().toLowerCase(Locale.ROOT);
                String val = line.substring(colon + 1).trim();
                if ("content-length".equals(name)) {
                    contentLen = Integer.parseInt(val);
                } else if ("authorization".equals(name)) {
                    authHeader = val;
                }
            }
            String expectedAuth = "Bearer " + bearerToken;
            if (bearerToken == null || !expectedAuth.equals(authHeader)) {
                writeJson(out, 401, new JSONObject().put("error", "Unauthorized"));
                return;
            }
            if (contentLen < 0 || contentLen > MAX_HTTP_BODY_BYTES) {
                writeJson(out, 413, new JSONObject().put("error", "Payload too large"));
                return;
            }
            byte[] bodyBytes = contentLen > 0 ? readExact(in, contentLen) : new byte[0];

            if ("GET".equals(method) && "/status".equals(path)) {
                Context ctx = appContext;
                if (ctx != null && !bundledPresent) inspectBundledAssets(ctx);
                JSONObject status = new JSONObject()
                    .put("ready", engineReady)
                    .put("bundled", bundledPresent)
                    .put("unpacking", unpacking)
                    .put("downloaded_bytes", downloadedBytes)
                    .put("total_bytes", totalBytes)
                    .put("backend", backendName)
                    .put("audio_supported", true)
                    .put("model", "gemma-4-e2b")
                    .put("error", lastError);
                writeJson(out, 200, status);
                return;
            }

            if ("POST".equals(method) && "/warmup".equals(path)) {
                triggerWarmupAsync();
                writeJson(out, 200, new JSONObject()
                    .put("warming", true)
                    .put("ready", engineReady)
                    .put("bundled", bundledPresent));
                return;
            }

            if ("POST".equals(method) && "/generate".equals(path)) {
                JSONObject req = bodyBytes.length > 0
                    ? new JSONObject(new String(bodyBytes, StandardCharsets.UTF_8))
                    : new JSONObject();
                String system = req.optString("system", "");
                String prompt = req.optString("prompt", "");
                String audioB64 = req.optString("audio_b64", "").trim();
                int maxTokens = req.optInt("max_tokens", 160);
                boolean singleLine = req.optBoolean("single_line", false);
                byte[] audioBytes = null;
                if (!audioB64.isEmpty() && !"null".equals(audioB64)) {
                    int comma = audioB64.indexOf(";base64,");
                    if (comma >= 0) audioB64 = audioB64.substring(comma + 8);
                    audioBytes = Base64.decode(audioB64, Base64.DEFAULT);
                }
                try {
                    String text = runInference(system, prompt, audioBytes, maxTokens, singleLine);
                    writeJson(out, 200, new JSONObject()
                        .put("text", text)
                        .put("backend", backendName));
                } catch (Exception err) {
                    writeJson(out, 503, new JSONObject()
                        .put("error", err.getMessage() != null ? err.getMessage() : "Inference failed"));
                }
                return;
            }

            writeJson(out, 404, new JSONObject().put("error", "Not found"));
        } catch (Exception ignored) {
        }
    }

    private static String readAsciiLine(InputStream in) throws IOException {
        ByteArrayOutputStream buf = new ByteArrayOutputStream(128);
        int b;
        while ((b = in.read()) != -1) {
            if (b == '\n') break;
            if (b != '\r') {
                if (buf.size() > 8192) throw new IOException("Header line too long");
                buf.write(b);
            }
        }
        if (b == -1 && buf.size() == 0) return null;
        return buf.toString("ISO-8859-1");
    }

    private static byte[] readExact(InputStream in, int len) throws IOException {
        byte[] data = new byte[len];
        int off = 0;
        while (off < len) {
            int n = in.read(data, off, len - off);
            if (n < 0) throw new IOException("Unexpected EOF");
            off += n;
        }
        return data;
    }

    private static byte[] readAllBytesBounded(InputStream in, int maxBytes) throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        byte[] buf = new byte[4096];
        int n;
        while ((n = in.read(buf)) != -1) {
            if (out.size() + n > maxBytes) throw new IOException("Stream exceeds limit");
            out.write(buf, 0, n);
        }
        return out.toByteArray();
    }

    private static void writeJson(OutputStream out, int code, JSONObject body) throws IOException {
        byte[] payload = body.toString().getBytes(StandardCharsets.UTF_8);
        String reason = switch (code) {
            case 200 -> "OK";
            case 400 -> "Bad Request";
            case 401 -> "Unauthorized";
            case 404 -> "Not Found";
            case 413 -> "Payload Too Large";
            default -> "Service Unavailable";
        };
        String headers = "HTTP/1.1 " + code + " " + reason + "\r\n"
            + "Content-Type: application/json; charset=utf-8\r\n"
            + "Content-Length: " + payload.length + "\r\n"
            + "Connection: close\r\n\r\n";
        out.write(headers.getBytes(StandardCharsets.US_ASCII));
        out.write(payload);
        out.flush();
    }
}
