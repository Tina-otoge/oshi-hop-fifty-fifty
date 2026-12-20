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
            default:
                return super.dispatchKeyEvent(event);
        }
    }

    // Result-screen SHARE (src/android_share.rs). Returns 1 once the share is queued on
    // the UI thread, 2 when the storage permission was requested first (API < 29).
    // Failures are logged and toasted, never thrown back into the game thread.
    public int oshiShareJpeg(final byte[] jpeg, final String name) {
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
                    oshiShareJpegNow(jpeg, name);
                } catch (Throwable e) {
                    Log.e("OSHIHOP", "share failed", e);
                    Toast.makeText(MainActivity.this, "Share failed", Toast.LENGTH_SHORT).show();
                }
            }
        });
        return 1;
    }

    private void oshiShareJpegNow(byte[] jpeg, String name) throws Exception {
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
        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType("image/jpeg");
        send.putExtra(Intent.EXTRA_STREAM, uri);
        send.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        startActivity(Intent.createChooser(send, "Share screenshot"));
    }
//% END

//% MAIN_ACTIVITY_ON_CREATE
        setVolumeControlStream(AudioManager.STREAM_MUSIC);
//% END
