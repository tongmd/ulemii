package dev.ulemii.android;

import static org.junit.Assert.*;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.net.Uri;
import java.util.*;
import org.json.JSONException;
import org.json.JSONObject;
import org.junit.After;
import org.junit.Before;
import org.junit.Test;
import org.junit.runner.RunWith;
import org.robolectric.Robolectric;
import org.robolectric.RobolectricTestRunner;
import org.robolectric.annotation.Config;
import org.robolectric.annotation.Implementation;
import org.robolectric.annotation.Implements;
import org.robolectric.shadow.api.Shadow;
import org.robolectric.shadows.ShadowActivity;

@RunWith(RobolectricTestRunner.class)
@Config(sdk = 35, shadows = MeituanTakeoutTest.Launcher.class)
public final class MeituanTakeoutTest {
    private static final String DELIVERY = "com.sankuai.meituan.takeoutnew";
    private static final String MAIN = "com.sankuai.meituan";
    private static final String QUERY = "拿铁 + 茶 &q=其他#门店?优惠=50%";
    private MainActivity activity;
    private PhoneTools phone;
    private Launcher launcher;

    // Exercise the real bridge and Android URI builder without opening another app.
    @Implements(Activity.class)
    public static class Launcher extends ShadowActivity {
        final List<Intent> attempts = new ArrayList<>();
        final Set<String> installed = new HashSet<>();
        boolean focused = true;

        @Implementation protected boolean hasWindowFocus() { return focused; }

        @Implementation protected void startActivity(Intent intent) {
            attempts.add(intent);
            if (!installed.contains(intent.getPackage())) throw new ActivityNotFoundException();
        }
    }

    @Before public void setUp() {
        activity = Robolectric.buildActivity(MainActivity.class).get();
        launcher = Shadow.extract(activity);
        phone = new PhoneTools(activity);
    }

    @After public void tearDown() { phone.close(); }

    private JSONObject request(String query, boolean userInitiated) throws JSONException {
        JSONObject args = new JSONObject().put("query", query)
            .put("package", "other.app").put("url", "https://example.com/");
        JSONObject message = new JSONObject().put("action", "meituanTakeout").put("args", args);
        List<String> replies = new ArrayList<>();
        phone.request(7, message, replies::add, userInitiated);
        assertEquals(1, replies.size());
        JSONObject reply = new JSONObject(replies.get(0));
        assertEquals(7, reply.getInt("phone"));
        return reply;
    }

    private void assertOpened(String query) throws JSONException {
        JSONObject reply = request(query, true);
        assertTrue(reply.getBoolean("ok"));
        assertEquals("opened", reply.getJSONObject("data").getString("status"));
    }

    private void assertError(JSONObject reply, int reason) throws JSONException {
        assertFalse(reply.getBoolean("ok"));
        assertEquals(activity.getString(reason), reply.getString("error"));
    }

    private static void assertSearch(Intent intent, String app, String base, String key, String query) {
        assertEquals(Intent.ACTION_VIEW, intent.getAction());
        assertEquals(app, intent.getPackage());
        Uri data = intent.getData();
        assertEquals(base, data.buildUpon().clearQuery().build().toString());
        assertEquals(Set.of(key), data.getQueryParameterNames());
        assertEquals(List.of(query), data.getQueryParameters(key));
    }

    @Test public void prefersDeliveryAppAndKeepsSpecialCharactersInOneParameter() throws JSONException {
        launcher.installed.addAll(List.of(DELIVERY, MAIN));
        assertOpened(QUERY);
        assertEquals(1, launcher.attempts.size());
        assertSearch(launcher.attempts.get(0), DELIVERY, "meituanwaimai://waimai.meituan.com/search",
            "query", QUERY);
    }

    @Test public void standaloneAppAcceptsMaximumLengthAfterTrimming() throws JSONException {
        launcher.installed.add(DELIVERY);
        String query = "茶".repeat(240);
        assertOpened(" " + query + " ");
        assertEquals(1, launcher.attempts.size());
        assertSearch(launcher.attempts.get(0), DELIVERY, "meituanwaimai://waimai.meituan.com/search",
            "query", query);
    }

    @Test public void fallsBackToMainAppWithDeliverySuffix() throws JSONException {
        launcher.installed.add(MAIN);
        assertOpened(QUERY);
        assertEquals(2, launcher.attempts.size());
        assertEquals(DELIVERY, launcher.attempts.get(0).getPackage());
        assertSearch(launcher.attempts.get(1), MAIN, "imeituan://www.meituan.com/search",
            "q", QUERY + " 外卖");
    }

    @Test public void reportsUnavailableWhenNeitherAppCanOpen() throws JSONException {
        assertError(request(QUERY, true), R.string.phone_unavailable);
        assertEquals(2, launcher.attempts.size());
        assertEquals(DELIVERY, launcher.attempts.get(0).getPackage());
        assertEquals(MAIN, launcher.attempts.get(1).getPackage());
    }

    @Test public void requiresBothFocusAndUserGesture() throws JSONException {
        launcher.installed.add(DELIVERY);
        assertError(request(QUERY, false), R.string.phone_foreground);
        launcher.focused = false;
        assertError(request(QUERY, true), R.string.phone_foreground);
        assertTrue(launcher.attempts.isEmpty());
    }

    @Test public void rejectsInvalidQueriesBeforeLaunching() throws JSONException {
        launcher.installed.add(DELIVERY);
        for (String query : List.of("   ", "a\0b", "x".repeat(241))) {
            assertError(request(query, true), R.string.phone_invalid);
        }
        assertTrue(launcher.attempts.isEmpty());
    }
}
