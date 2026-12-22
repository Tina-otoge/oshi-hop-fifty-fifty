// Injected into miniquad's MainActivity by cargo-quad-apk (see quad.toml at the crate
// root). Sections between the //% markers land in the matching spots of
// miniquad's java/MainActivity.java.

//% IMPORTS
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.pm.PackageManager;
import android.media.AudioManager;
import android.net.Uri;
import android.provider.MediaStore;
import android.widget.Toast;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import java.io.OutputStream;
//% END

//% MAIN_ACTIVITY_BODY
    // miniquad's view consumes every key, so the hardware volume keys reached the game
    // instead of changing the volume. Unhandled here, the window adjusts the media volume.
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        switch (event.getKeyCode()) {
            case KeyEvent.KEYCODE_VOLUME_UP:
            case KeyEvent.KEYCODE_VOLUME_DOWN:
            case KeyEvent.KEYCODE_VOLUME_MUTE:
                return false;
            case KeyEvent.KEYCODE_BACK:
                // miniquad drops the repeat flag: a held button would press Back over and over.
                return event.getRepeatCount() > 0 || super.dispatchKeyEvent(event);
            default:
                return super.dispatchKeyEvent(event);
        }
    }

    // Android 16 (targetSdk 36) no longer sends KEYCODE_BACK for the Back button or edge
    // swipe and closes the activity unless a callback takes it. Older versions ignore the
    // callback and keep sending the key, so the game never sees both.
    private void oshiRegisterBack() {
        if (Build.VERSION.SDK_INT < 33) {
            return;
        }
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT,
                new OnBackInvokedCallback() {
                    @Override
                    public void onBackInvoked() {
                        QuadNative.surfaceOnKeyDown(KeyEvent.KEYCODE_BACK);
                        QuadNative.surfaceOnKeyUp(KeyEvent.KEYCODE_BACK);
                    }
                });
    }

    // Result-screen SHARE and COPY (src/android_share.rs): the JPEG goes to MediaStore,
    // then the share chooser opens, or with `copy` its content URI goes on the clipboard.
    // Returns 1 once queued on the UI thread, 2 when the storage permission was requested
    // first (API < 29). Failures are logged and toasted, never thrown into the game thread.
    public int oshiShareJpeg(final byte[] jpeg, final String name, final boolean copy) {
        if (Build.VERSION.SDK_INT < 29
                && checkSelfPermission("android.permission.WRITE_EXTERNAL_STORAGE")
                        != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {"android.permission.WRITE_EXTERNAL_STORAGE"}, 0);
            return 2;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    oshiShareJpegNow(jpeg, name, copy);
                } catch (Throwable e) {
                    Log.e("OSHIHOP", "share failed", e);
                    String what = copy ? "Copy failed" : "Share failed";
                    Toast.makeText(MainActivity.this, what, Toast.LENGTH_SHORT).show();
                }
            }
        });
        return 1;
    }

    private void oshiShareJpegNow(byte[] jpeg, String name, boolean copy) throws Exception {
        ContentResolver resolver = getContentResolver();
        ContentValues values = new ContentValues();
        values.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
        values.put(MediaStore.MediaColumns.MIME_TYPE, "image/jpeg");
        if (Build.VERSION.SDK_INT >= 29) {
            values.put(MediaStore.MediaColumns.RELATIVE_PATH, "Pictures/OSHI HOP");
            values.put(MediaStore.MediaColumns.IS_PENDING, 1);
        }
        Uri uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values);
        if (uri == null) {
            throw new IllegalStateException("MediaStore insert failed");
        }
        OutputStream out = resolver.openOutputStream(uri);
        if (out == null) {
            throw new IllegalStateException("cannot open " + uri);
        }
        try {
            out.write(jpeg);
        } finally {
            out.close();
        }
        if (Build.VERSION.SDK_INT >= 29) {
            ContentValues done = new ContentValues();
            done.put(MediaStore.MediaColumns.IS_PENDING, 0);
            resolver.update(uri, done, null, null);
        }
        if (copy) {
            ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
            clipboard.setPrimaryClip(ClipData.newUri(resolver, "OSHI HOP screenshot", uri));
            return;
        }
        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType("image/jpeg");
        send.putExtra(Intent.EXTRA_STREAM, uri);
        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        startActivity(Intent.createChooser(send, "Share screenshot"));
    }

    // Main menu QUIT (src/android_quit.rs): the game loop has ended, so close the
    // activity and drop it from recents instead of leaving its black window up.
    public void oshiQuit() {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                finishAndRemoveTask();
            }
        });
    }
//% END

//% MAIN_ACTIVITY_ON_CREATE
        setVolumeControlStream(AudioManager.STREAM_MUSIC);
        oshiRegisterBack();
//% END
