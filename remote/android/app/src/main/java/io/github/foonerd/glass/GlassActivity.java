package io.github.foonerd.glass;

import android.Manifest;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.SystemClock;
import android.provider.Settings;
import android.util.Log;
import android.view.WindowManager;

import org.libsdl.app.SDLActivity;

/**
 * The display's activity: SDL's, with the display run as a remote, the
 * screen kept on, a multicast lock so the Wi-Fi delivers the broadcasts
 * players announce themselves with, and the app's access to the device's
 * files: the display is told whether the app has it, and when the display
 * asks, Android's own question or screen for it is opened.
 */
public class GlassActivity extends SDLActivity {
    private static final String TAG = "glass";

    /**
     * The display's message when the themes folder on this device cannot
     * be read: Android lets an app read what other apps put under Download
     * only with access to the device's files. COMMAND_USER + 1 on the
     * native side.
     */
    private static final int ASK_STORAGE_ACCESS = COMMAND_USER + 1;
    /** The read permission's question, as its answer names it. */
    private static final int STORAGE_QUESTION = 0x676c;
    /** Asks closer together than this are one ask: one screen, not two. */
    private static final long ONE_ASK_MS = 1500;
    /** An answer sooner than this is Android's own: no question was put to anyone. */
    private static final long NO_QUESTION_MS = 1000;

    private WifiManager.MulticastLock multicast;
    /** Between onResume and onPause: Android opens a screen only for the app in front. */
    private boolean inFront;
    /** The display asked while the app was not in front: asked when it is. */
    private boolean askWhenInFront;
    private long askedAt;
    /** Whether Android would explain the permission, read before its question is put. */
    private boolean explainedBefore;

    /**
     * Whether the app has access to the device's files, told to the
     * display: at the start, whenever the app comes to the front, which is
     * also the way back from Android's screen, and with every answer to
     * the permission's question.
     */
    private static native void storageAccess(boolean given, int api);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        WifiManager wifi = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
        if (wifi != null) {
            multicast = wifi.createMulticastLock("glass");
            multicast.setReferenceCounted(false);
            multicast.acquire();
        }
        tellStorageAccess();
    }

    @Override
    protected void onResume() {
        super.onResume();
        inFront = true;
        tellStorageAccess();
        if (askWhenInFront) {
            askWhenInFront = false;
            askStorageAccess();
        }
    }

    @Override
    protected void onPause() {
        inFront = false;
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        if (multicast != null && multicast.isHeld()) {
            multicast.release();
        }
        super.onDestroy();
    }

    @Override
    protected String[] getLibraries() {
        return new String[] { "SDL2", "main" };
    }

    @Override
    protected String[] getArguments() {
        return new String[] { "--remote" };
    }

    @Override
    protected boolean onUnhandledMessage(int command, Object param) {
        if (command != ASK_STORAGE_ACCESS) {
            return super.onUnhandledMessage(command, param);
        }
        askStorageAccess();
        return true;
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        if (requestCode != STORAGE_QUESTION) {
            super.onRequestPermissionsResult(requestCode, permissions, grantResults);
            return;
        }
        tellStorageAccess();
        // Refused for good at an earlier question, Android puts none and
        // answers no by itself, at once: the app's own screen in the
        // system's settings, where Permissions gives the access. A no
        // given to the question just put is the user's answer and is
        // left at that.
        boolean unasked = SystemClock.elapsedRealtime() - askedAt < NO_QUESTION_MS;
        if (!hasStorageAccess() && unasked && !explainedBefore
                && !shouldShowRequestPermissionRationale(Manifest.permission.READ_EXTERNAL_STORAGE)) {
            open(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + getPackageName())));
        }
    }

    /**
     * Whether the app reads the device's files: "All files access" from
     * Android 11, the read permission before it.
     */
    private boolean hasStorageAccess() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            return Environment.isExternalStorageManager();
        }
        return checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED;
    }

    private void tellStorageAccess() {
        try {
            storageAccess(hasStorageAccess(), Build.VERSION.SDK_INT);
        } catch (UnsatisfiedLinkError e) {
            // The display's library is not loaded: SDL says so on the screen.
            Log.w(TAG, "the display was not told of the access to the device's files: " + e.getMessage());
        }
    }

    /**
     * Android's own way to give the app access to the device's files: the
     * screen "All files access" from Android 11, the read permission's
     * question before it. Nothing when the access is there already. Asked
     * while the app is not in front, as from its settings page open in a
     * browser on this device, it is put when the app is in front again:
     * Android opens no screen for an app behind another.
     */
    private void askStorageAccess() {
        if (hasStorageAccess()) {
            tellStorageAccess();
            return;
        }
        if (!inFront) {
            askWhenInFront = true;
            return;
        }
        long now = SystemClock.elapsedRealtime();
        if (askedAt != 0 && now - askedAt < ONE_ASK_MS) {
            return;
        }
        askedAt = now;
        Uri app = Uri.parse("package:" + getPackageName());
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            // The app's own switch; the list of apps where a device has no
            // such screen; the app's settings where it has neither.
            if (!open(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, app))
                    && !open(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION))) {
                open(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app));
            }
        } else {
            explainedBefore = shouldShowRequestPermissionRationale(Manifest.permission.READ_EXTERNAL_STORAGE);
            requestPermissions(new String[] { Manifest.permission.READ_EXTERNAL_STORAGE }, STORAGE_QUESTION);
        }
    }

    /** A screen of the system's opened; false where this device has none for it. */
    private boolean open(Intent screen) {
        try {
            startActivity(screen);
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            Log.w(TAG, "this device opens no screen for " + screen.getAction() + ": " + e.getMessage());
            return false;
        }
    }
}
