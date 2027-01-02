package dev.ulemii.android;

import static android.Manifest.permission.*;
import static android.app.Activity.RESULT_CANCELED;
import static android.app.Activity.RESULT_OK;

import android.content.*;
import android.net.Uri;
import android.provider.CalendarContract;
import android.provider.ContactsContract;
import android.provider.Settings;
import android.speech.RecognizerIntent;
import java.util.*;
import java.util.concurrent.*;
import java.util.function.Consumer;
import org.json.*;

/** Native operations are reachable only over the current shell's private port. */
final class PhoneTools {
    private final MainActivity activity;
    private final PhoneRecords records;
    private final ThreadPoolExecutor worker = new ThreadPoolExecutor(
        1, 1, 20, TimeUnit.SECONDS, new ArrayBlockingQueue<>(16));
    private Reply permissionReply;
    private Reply pendingAudioReply;
    private volatile int generation;
    // Request codes are activity-wide. Do not reuse a detached session's code
    // if the user opens another workspace before a recognizer returns.
    private static int nextVoiceCode = 4096;
    private int voiceCode;
    private Reply voiceReply;
    private String transcript;
    private final Runnable expireVoice = this::clearVoice;

    PhoneTools(MainActivity activity) {
        this.activity = activity;
        records = new PhoneRecords(activity.getApplicationContext());
        worker.allowCoreThreadTimeOut(true);
    }

    void detach() {
        generation++;
        permissionReply = null;
        pendingAudioReply = null;
        GemmaEdgeEngine.cancelRecording();
        clearVoice();
        worker.getQueue().clear();
    }

    void close() {
        detach();
        worker.shutdownNow();
    }

    private final class Reply {
        final int id, document = generation;
        final Consumer<String> sender;
        Reply(int id, Consumer<String> sender) { this.id = id; this.sender = sender; }

        void send(boolean ok, Object data) {
            activity.runOnUiThread(() -> {
                if (generation != document || activity.isDestroyed()) return;
                try {
                    sender.accept(new JSONObject().put("phone", id).put("ok", ok)
                        .put(ok ? "data" : "error", data).toString());
                } catch (JSONException impossible) { throw new AssertionError(impossible); }
            });
        }

        void ok(Object data) { send(true, data); }
        void fail(int reason) { send(false, activity.getString(reason)); }
    }

    private String access(String authority, String... permissions) {
        if (activity.getPackageManager().resolveContentProvider(authority, 0) == null) return "unavailable";
        return activity.phonePermissions.status(permissions);
    }

    private boolean supports(String action, String uri) {
        return new Intent(action, Uri.parse(uri)).resolveActivity(activity.getPackageManager()) != null;
    }

    private void status(Reply reply) {
        try {
            String cal = access(CalendarContract.AUTHORITY, READ_CALENDAR, WRITE_CALENDAR);
            reply.ok(new JSONObject().put("calendar", cal)
                .put("biometricAvailable", activity.biometricAvailable())
                .put("biometricEnabled", activity.biometricEnabled())
                .put("nativeLink", true)
                .put("contacts", access(ContactsContract.AUTHORITY, READ_CONTACTS))
                .put("microphone", activity.phonePermissions.status(RECORD_AUDIO))
                .put("directAudio", true)
                .put("sms", supports(Intent.ACTION_SENDTO, "smsto:"))
                .put("maps", supports(Intent.ACTION_VIEW, "geo:0,0?q=map"))
                .put("reminders", !"unavailable".equals(cal)));
        } catch (JSONException | RuntimeException ex) { reply.fail(R.string.phone_failed); }
    }

    // Querying status or using another action never causes a permission prompt.
    private void connect(JSONArray scopes, Reply reply) throws JSONException {
        if (activity.phonePermissions.busy()) { reply.fail(R.string.phone_busy); return; }
        if (scopes.length() == 0 || scopes.length() > 2) throw new IllegalArgumentException();
        Set<String> requested = new LinkedHashSet<>();
        for (int i = 0; i < scopes.length(); i++) {
            switch (scopes.getString(i)) {
                case "calendar" -> { requested.add(READ_CALENDAR); requested.add(WRITE_CALENDAR); }
                case "contacts" -> requested.add(READ_CONTACTS);
                case "microphone" -> requested.add(RECORD_AUDIO);
                default -> throw new IllegalArgumentException();
            }
        }
        String[] missing = activity.phonePermissions.begin(requested);
        if (missing.length == 0) { status(reply); return; }
        permissionReply = reply;
        try {
            activity.requestPermissions(missing, PhonePermissions.CONNECT);
        } catch (RuntimeException ex) {
            activity.phonePermissions.cancel();
            permissionReply = null;
            reply.fail(R.string.phone_permission);
        }
    }

    void permissionsResult() {
        if (pendingAudioReply != null) {
            Reply audioReply = pendingAudioReply;
            pendingAudioReply = null;
            if (activity.checkSelfPermission(RECORD_AUDIO)
                    == android.content.pm.PackageManager.PERMISSION_GRANTED) {
                startAudioCapture(audioReply);
            } else {
                audioReply.fail(R.string.phone_permission);
            }
            return;
        }
        if (permissionReply == null) return;
        Reply reply = permissionReply;
        permissionReply = null;
        status(reply);
    }

    private void startAudioCapture(Reply reply) {
        try {
            GemmaEdgeEngine.startRecording();
            reply.ok(new JSONObject().put("recording", true));
        } catch (java.io.IOException | JSONException | RuntimeException err) {
            reply.fail(R.string.dictation_unavailable);
        }
    }

    private void audioRecord(Reply reply) {
        if (activity.checkSelfPermission(RECORD_AUDIO)
                == android.content.pm.PackageManager.PERMISSION_GRANTED) {
            startAudioCapture(reply);
            return;
        }
        if (activity.phonePermissions.busy()) {
            reply.fail(R.string.phone_busy);
            return;
        }
        String[] missing = activity.phonePermissions.begin(Set.of(RECORD_AUDIO));
        if (missing.length == 0) {
            reply.fail(R.string.phone_permission);
            return;
        }
        pendingAudioReply = reply;
        try {
            activity.requestPermissions(missing, PhonePermissions.CONNECT);
        } catch (RuntimeException ex) {
            activity.phonePermissions.cancel();
            pendingAudioReply = null;
            reply.fail(R.string.phone_permission);
        }
    }

    private void clearVoice() {
        activity.getWindow().getDecorView().removeCallbacks(expireVoice);
        voiceCode = 0;
        voiceReply = null;
        transcript = null;
    }

    private void dictate(String language, Reply reply) {
        if (!"zh-CN".equals(language) && !"en-US".equals(language)) {
            reply.fail(R.string.phone_invalid);
            return;
        }
        if (voiceReply != null) { reply.fail(R.string.phone_busy); return; }
        if (nextVoiceCode > 65535) nextVoiceCode = 4096;
        voiceCode = nextVoiceCode++;
        voiceReply = reply;
        Intent speech = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
            .putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1);
        try {
            activity.startActivityForResult(speech, voiceCode);
            activity.getWindow().getDecorView().postDelayed(expireVoice, 120_000);
        } catch (RuntimeException unavailable) {
            clearVoice();
            reply.fail(R.string.dictation_unavailable);
        }
    }

    // Android delivers the result before onResume, possibly while the
    // workspace is locked. Keep it in memory until the same shell is unlocked.
    void voiceResult(int request, int result, Intent data) {
        if (voiceReply == null || voiceCode == 0 || request != voiceCode) return;
        voiceCode = 0;
        if (result == RESULT_CANCELED || result == RecognizerIntent.RESULT_NO_MATCH) {
            transcript = "";
        } else if (result == RESULT_OK && data != null) {
            try {
                var matches = data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS);
                if (matches != null && !matches.isEmpty()) {
                    String text = matches.get(0);
                    if (text != null && text.length() <= 24000) transcript = text.trim();
                }
            } catch (RuntimeException malformed) { transcript = null; }
        }
    }

    void resumeVoice() {
        if (voiceReply == null || voiceCode != 0) return;
        Reply reply = voiceReply;
        String text = transcript;
        clearVoice();
        if (text == null) { reply.fail(R.string.dictation_unavailable); return; }
        try { reply.ok(new JSONObject().put("text", text)); }
        catch (JSONException impossible) { throw new AssertionError(impossible); }
    }

    void request(int id, JSONObject message, Consumer<String> sender, boolean userInitiated) {
        Reply reply = new Reply(id, sender);
        try {
            String action = message.getString("action");
            JSONObject args = message.has("args") ? message.getJSONObject("args") : new JSONObject();
            if (action.equals("status")) { status(reply); return; }
            if (action.equals("multidriveStatus")) {
                reply.ok(EmbeddedRuntime.statusSnapshot(activity.getApplicationContext()));
                return;
            }
            if (activity.isFinishing() || !activity.hasWindowFocus()) {
                reply.fail(R.string.phone_foreground);
                return;
            }
            switch (action) {
                case "audioRecord" -> {
                    if (userInitiated) audioRecord(reply);
                    else reply.fail(R.string.phone_foreground);
                }
                case "audioStop" -> worker.execute(() -> {
                    if (generation != reply.document) return;
                    try {
                        reply.ok(GemmaEdgeEngine.stopRecording());
                    } catch (java.io.IOException | JSONException | RuntimeException err) {
                        reply.fail(R.string.dictation_unavailable);
                    }
                });
                case "audioCancel" -> {
                    GemmaEdgeEngine.cancelRecording();
                    reply.ok(new JSONObject().put("canceled", true));
                }
                case "dictate" -> {
                    if (userInitiated) dictate(args.getString("lang"), reply);
                    else reply.fail(R.string.phone_foreground);
                }
                case "connect" -> {
                    if (userInitiated) connect(args.getJSONArray("scopes"), reply);
                    else reply.fail(R.string.phone_foreground);
                }
                case "biometric" -> {
                    if (!userInitiated || !(args.opt("enabled") instanceof Boolean enabled)) {
                        reply.fail(R.string.phone_foreground);
                        return;
                    }
                    activity.biometric(enabled, ok -> {
                        if (ok) status(reply); else reply.fail(R.string.unlock_failed);
                    });
                }
                case "linkAccount" -> {
                    if (!userInitiated) { reply.fail(R.string.phone_foreground); return; }
                    activity.linkAccount(args.getString("path"), code -> {
                        if (code == null || code.isEmpty()) { reply.fail(R.string.link_cancelled); return; }
                        try { reply.ok(new JSONObject().put("code", code)); }
                        catch (JSONException impossible) { throw new AssertionError(impossible); }
                    });
                }
                case "signOut" -> { reply.ok(new JSONObject()); activity.signOut(); }
                case "meituanTakeout" -> {
                    if (!userInitiated) { reply.fail(R.string.phone_foreground); return; }
                    String query = PhoneRecords.field(args, "query", 240);
                    // Only a search string crosses the bridge. No URLs, package names or
                    // checkout actions are accepted from a generated app or search result.
                    try {
                        activity.startActivity(new Intent(Intent.ACTION_VIEW,
                            Uri.parse("meituanwaimai://waimai.meituan.com/search").buildUpon()
                                .appendQueryParameter("query", query).build())
                            .setPackage("com.sankuai.meituan.takeoutnew"));
                    } catch (ActivityNotFoundException unavailable) {
                        activity.startActivity(new Intent(Intent.ACTION_VIEW,
                            Uri.parse("imeituan://www.meituan.com/search").buildUpon()
                                .appendQueryParameter("q", query + " 外卖").build())
                            .setPackage("com.sankuai.meituan"));
                    }
                    reply.ok(new JSONObject().put("status", "opened"));
                }
                case "wirelessSettings" -> {
                    try {
                        activity.startActivity(new Intent(Settings.ACTION_APPLICATION_DEVELOPMENT_SETTINGS));
                    } catch (ActivityNotFoundException fallback) {
                        activity.startActivity(new Intent(Settings.ACTION_SETTINGS));
                    }
                    reply.ok(new JSONObject().put("status", "opened"));
                }
                case "openExternal" -> {
                    String url = args.getString("url").trim();
                    if (!url.startsWith("https://auth.openai.com/")
                            && !url.startsWith("https://accounts.google.com/o/oauth2/")) {
                        throw new IllegalArgumentException();
                    }
                    if (!activity.openBrowser(Uri.parse(url))) {
                        reply.fail(R.string.no_browser);
                        return;
                    }
                    reply.ok(new JSONObject().put("status", "opened"));
                }
                case "calendar.list", "calendar.add", "contacts.find", "reminder" ->
                    worker.execute(() -> {
                        if (generation != reply.document) return;
                        try {
                            reply.ok(records.run(action, args));
                        } catch (PhoneRecords.Failure e) {
                            reply.fail(e.reason);
                        } catch (SecurityException e) {
                            reply.fail(R.string.phone_permission);
                        } catch (JSONException | IllegalArgumentException | java.time.DateTimeException e) {
                            reply.fail(R.string.phone_invalid);
                        } catch (RuntimeException e) {
                            reply.fail(R.string.phone_failed);
                        }
                    });
                default -> {
                    activity.startActivity(external(action, args));
                    reply.ok(new JSONObject().put("status", "opened"));
                }
            }
        } catch (RejectedExecutionException ex) {
            reply.fail(R.string.phone_busy);
        } catch (ActivityNotFoundException | SecurityException ex) {
            reply.fail(R.string.phone_unavailable);
        } catch (JSONException | IllegalArgumentException ex) {
            reply.fail(R.string.phone_invalid);
        } catch (RuntimeException ex) {
            reply.fail(R.string.phone_failed);
        }
    }

    private Intent external(String action, JSONObject args) throws JSONException {
        return switch (action) {
            case "sms" -> {
                String phone = args.optString("phone").trim();
                if (!phone.isEmpty() && !phone.matches("\\+?[0-9][0-9 ()-]{0,39}"))
                    throw new IllegalArgumentException();
                yield new Intent(Intent.ACTION_SENDTO, Uri.parse("smsto:" + Uri.encode(phone, "+")))
                    .putExtra("sms_body", PhoneRecords.field(args, "body", 4096));
            }
            case "maps" -> new Intent(Intent.ACTION_VIEW,
                Uri.parse("geo:0,0?q=" + Uri.encode(PhoneRecords.field(args, "query", 512))));
            case "share" -> Intent.createChooser(new Intent(Intent.ACTION_SEND)
                .setType("text/plain").putExtra(Intent.EXTRA_TEXT, PhoneRecords.field(args, "text", 24000)), null);
            case "settings" -> new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.parse("package:" + activity.getPackageName()));
            case "openBrowser" -> {
                String path = args.getString("path");
                if (!path.matches("/auth/link/[a-f0-9]{64}")) throw new IllegalArgumentException();
                yield new Intent(Intent.ACTION_VIEW, Uri.parse(Transport.HOME + path.substring(1)))
                    .addCategory(Intent.CATEGORY_BROWSABLE);
            }
            default -> throw new IllegalArgumentException();
        };
    }
}
