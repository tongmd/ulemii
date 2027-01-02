package dev.ulemii.android;

import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import android.os.Build;
import java.io.File;
import java.net.InetAddress;
import java.net.NetworkInterface;
import java.security.SecureRandom;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** In-process embedded Ulemii + multiDrive runtime for computer-free on-device operation. */
final class EmbeddedRuntime {
    private static final String LOCAL_PREFIX = "local:";
    private static final String PREFS = "ulemii.embedded.runtime";
    private static final String ADB_CONNECT_SERVICE = "_adb-tls-connect._tcp.";
    private static final String ADB_PAIRING_SERVICE = "_adb-tls-pairing._tcp.";

    private static final boolean LOADED;
    private static final ExecutorService WORKER = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "ulemii-embedded-host");
        t.setDaemon(true);
        return t;
    });

    private static volatile int ulemiiPort;
    private static volatile int pairPort;
    private static volatile int connectPort;
    private static volatile boolean discoveryStarted;

    static {
        boolean ok;
        try {
            System.loadLibrary("ulemii_android");
            ok = true;
        } catch (UnsatisfiedLinkError err) {
            ok = false;
        }
        LOADED = ok;
    }

    private EmbeddedRuntime() {}

    static boolean isLocalSession(String secret) {
        return secret != null && secret.startsWith(LOCAL_PREFIX) && secret.length() > LOCAL_PREFIX.length() + 16;
    }

    static String tokenOf(String secret) {
        return isLocalSession(secret) ? secret.substring(LOCAL_PREFIX.length()) : secret;
    }

    static synchronized String ensureLocalSecret(Context context) {
        SharedPreferences prefs = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE);
        String existing = prefs.getString("secret", null);
        if (isLocalSession(existing)) return existing;
        byte[] bytes = new byte[32];
        new SecureRandom().nextBytes(bytes);
        StringBuilder sb = new StringBuilder(LOCAL_PREFIX.length() + 3 + 64);
        sb.append(LOCAL_PREFIX).append("ua_");
        for (byte b : bytes) sb.append(Integer.toHexString(0x100 | (b & 0xff)), 1, 3);
        String generated = sb.toString();
        prefs.edit().putString("secret", generated).commit();
        return generated;
    }

    static synchronized int ensureStarted(Context context, String secret) {
        if (!LOADED || !isLocalSession(secret)) return -1;
        Context app = context.getApplicationContext();
        if (ulemiiPort <= 0) {
            File dir = new File(app.getFilesDir(), "embedded");
            String tok = tokenOf(secret);
            String gemmaUrl = GemmaEdgeEngine.ensureStarted(app, tok);
            int started = nativeStart(dir.getAbsolutePath(), tok, gemmaUrl);
            if (started <= 0) return -1;
            ulemiiPort = started;
        }
        syncInstalledApps(app);
        startWirelessDiscovery(app);
        return ulemiiPort;
    }

    static void syncInstalledApps(Context context) {
        if (!LOADED || ulemiiPort <= 0) return;
        Context app = context.getApplicationContext();
        WORKER.execute(() -> {
            try {
                PackageManager pm = app.getPackageManager();
                Intent main = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
                List<ResolveInfo> resolved = queryLauncherActivities(pm, main);
                String selfPkg = app.getPackageName();
                Map<String, String> seen = new LinkedHashMap<>();
                for (ResolveInfo info : resolved) {
                    if (info.activityInfo == null) continue;
                    String pkg = info.activityInfo.packageName;
                    if (pkg == null || pkg.isEmpty() || pkg.equals(selfPkg) || seen.containsKey(pkg)) continue;
                    CharSequence cs = info.loadLabel(pm);
                    seen.put(pkg, cs != null ? cs.toString().trim() : "");
                }
                JSONArray arr = new JSONArray();
                for (Map.Entry<String, String> entry : seen.entrySet()) {
                    JSONObject item = new JSONObject().put("package", entry.getKey());
                    if (!entry.getValue().isEmpty()) item.put("label", entry.getValue());
                    arr.put(item);
                }
                nativeSyncApps(arr.toString());
            } catch (RuntimeException | JSONException ignored) {
            }
        });
    }

    @SuppressWarnings("deprecation")
    private static List<ResolveInfo> queryLauncherActivities(PackageManager pm, Intent intent) {
        if (Build.VERSION.SDK_INT >= 33) {
            return pm.queryIntentActivities(intent, PackageManager.ResolveInfoFlags.of(0));
        }
        return pm.queryIntentActivities(intent, 0);
    }

    private static synchronized void startWirelessDiscovery(Context app) {
        if (discoveryStarted) return;
        NsdManager nsd = app.getSystemService(NsdManager.class);
        if (nsd == null) return;
        discoveryStarted = true;
        discoverService(nsd, ADB_CONNECT_SERVICE, true);
        discoverService(nsd, ADB_PAIRING_SERVICE, false);
    }

    private static void discoverService(NsdManager nsd, String serviceType, boolean isConnect) {
        try {
            nsd.discoverServices(serviceType, NsdManager.PROTOCOL_DNS_SD, new NsdManager.DiscoveryListener() {
                @Override public void onStartDiscoveryFailed(String type, int errorCode) {}
                @Override public void onStopDiscoveryFailed(String type, int errorCode) {}
                @Override public void onDiscoveryStarted(String type) {}
                @Override public void onDiscoveryStopped(String type) {}
                @Override public void onServiceLost(NsdServiceInfo service) {}

                @Override public void onServiceFound(NsdServiceInfo service) {
                    resolve(nsd, service, isConnect);
                }
            });
        } catch (RuntimeException ignored) {
        }
    }

    @SuppressWarnings("deprecation")
    private static void resolve(NsdManager nsd, NsdServiceInfo service, boolean isConnect) {
        try {
            nsd.resolveService(service, new NsdManager.ResolveListener() {
                @Override public void onResolveFailed(NsdServiceInfo serviceInfo, int errorCode) {}

                @Override public void onServiceResolved(NsdServiceInfo info) {
                    int port = info.getPort();
                    if (port <= 0 || !belongsToThisDevice(info)) return;
                    if (isConnect) {
                        connectPort = port;
                        if (LOADED && ulemiiPort > 0) nativeConnectAdb(port);
                    } else {
                        pairPort = port;
                    }
                }
            });
        } catch (RuntimeException ignored) {
        }
    }

    @SuppressWarnings("deprecation")
    private static boolean belongsToThisDevice(NsdServiceInfo info) {
        List<InetAddress> hosts = Build.VERSION.SDK_INT >= 34
            ? info.getHostAddresses()
            : (info.getHost() != null ? Collections.singletonList(info.getHost()) : Collections.emptyList());
        if (hosts.isEmpty()) return true;
        for (InetAddress addr : hosts) {
            if (addr == null) continue;
            if (addr.isLoopbackAddress()) return true;
            try {
                if (NetworkInterface.getByInetAddress(addr) != null) return true;
            } catch (Exception ignored) {
            }
        }
        return false;
    }

    static JSONObject statusSnapshot(Context context) throws JSONException {
        syncInstalledApps(context);
        return new JSONObject()
            .put("embedded", LOADED && ulemiiPort > 0)
            .put("pairPort", pairPort)
            .put("connectPort", connectPort)
            .put("gemmaBundled", GemmaEdgeEngine.isBundled())
            .put("gemmaReady", GemmaEdgeEngine.isReady());
    }

    private static native int nativeStart(String dataDir, String token, String gemmaUrl);
    private static native void nativeSyncApps(String appsJson);
    private static native void nativeConnectAdb(int port);
}
