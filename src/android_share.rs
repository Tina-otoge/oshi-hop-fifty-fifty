//! Android half of the result-screen screenshot (see src/shot.rs): insert the JPEG into
//! MediaStore, then fire an ACTION_SEND chooser so the user picks where to share it.
//! API 29+ needs no permission; below that MediaStore writes need
//! WRITE_EXTERNAL_STORAGE (declared with maxSdk 28 in Cargo.toml), requested on demand.

use std::ffi::CString;

use macroquad::miniquad::native::android::{self, ndk_sys, ndk_utils};

type Env = *mut ndk_sys::JNIEnv;

fn find_class(env: Env, name: &str) -> ndk_sys::jclass {
    let c = CString::new(name).unwrap();
    // SAFETY: env is a live JNIEnv on this thread and name a valid binary class name.
    unsafe { (**env).FindClass.unwrap()(env, c.as_ptr()) }
}

fn static_field_id(env: Env, class: ndk_sys::jclass, name: &str, sig: &str) -> ndk_sys::jfieldID {
    let n = CString::new(name).unwrap();
    let s = CString::new(sig).unwrap();
    // SAFETY: as above.
    unsafe { (**env).GetStaticFieldID.unwrap()(env, class, n.as_ptr(), s.as_ptr()) }
}

fn static_method_id(env: Env, class: ndk_sys::jclass, name: &str, sig: &str) -> ndk_sys::jmethodID {
    let n = CString::new(name).unwrap();
    let s = CString::new(sig).unwrap();
    // SAFETY: as above.
    unsafe { (**env).GetStaticMethodID.unwrap()(env, class, n.as_ptr(), s.as_ptr()) }
}

fn new_string(env: Env, s: &str) -> ndk_sys::jstring {
    let c = CString::new(s).unwrap();
    // SAFETY: as above; CString bytes are valid modified-UTF-8 for these ASCII strings.
    unsafe { (**env).NewStringUTF.unwrap()(env, c.as_ptr()) }
}

fn has_exception(env: Env) -> bool {
    // SAFETY: as above.
    unsafe { (**env).ExceptionCheck.unwrap()(env) != 0 }
}

fn clear_exception(env: Env) {
    // SAFETY: as above.
    unsafe {
        if has_exception(env) {
            (**env).ExceptionClear.unwrap()(env);
        }
    }
}

/// Insert `jpeg` into `MediaStore.Images` as `name` and start the share chooser for the
/// resulting content URI. Ok carries the toast line.
pub fn share_jpeg(jpeg: &[u8], name: &str) -> Result<String, String> {
    // SAFETY: miniquad sets ACTIVITY (a global ref) before user code runs; every JNI call
    // below uses the activity or an object derived from it, on this thread only.
    unsafe {
        let activity = android::ACTIVITY;
        if activity.is_null() {
            return Err("share: no activity".to_string());
        }
        let env = android::attach_jni_env();
        let err = |msg: &str| {
            clear_exception(env);
            Err(msg.to_string())
        };

        // API level picks the MediaStore column set and the pre-29 permission path.
        let version_class = find_class(env, "android/os/Build$VERSION");
        let sdk_field = static_field_id(env, version_class, "SDK_INT", "I");
        let sdk = (**env).GetStaticIntField.unwrap()(env, version_class, sdk_field);
        if sdk < 29 {
            let perm = new_string(env, "android.permission.WRITE_EXTERNAL_STORAGE");
            let granted = ndk_utils::call_int_method!(
                env,
                activity,
                "checkSelfPermission",
                "(Ljava/lang/String;)I",
                perm
            );
            if granted != 0 {
                // PERMISSION_GRANTED == 0; ask once, the next tap shares with the grant.
                let string_class = find_class(env, "java/lang/String");
                let arr =
                    (**env).NewObjectArray.unwrap()(env, 1, string_class, std::ptr::null_mut());
                (**env).SetObjectArrayElement.unwrap()(env, arr, 0, perm);
                ndk_utils::call_void_method!(
                    env,
                    activity,
                    "requestPermissions",
                    "([Ljava/lang/String;I)V",
                    arr,
                    0
                );
                return Ok("GRANT STORAGE, THEN TAP SCREENSHOT AGAIN".to_string());
            }
        }

        let cr = ndk_utils::call_object_method!(
            env,
            activity,
            "getContentResolver",
            "()Landroid/content/ContentResolver;"
        );
        if cr.is_null() {
            return err("share: no content resolver");
        }

        // MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        let media_class = find_class(env, "android/provider/MediaStore$Images$Media");
        let uri_field = static_field_id(
            env,
            media_class,
            "EXTERNAL_CONTENT_URI",
            "Landroid/net/Uri;",
        );
        let images_uri = (**env).GetStaticObjectField.unwrap()(env, media_class, uri_field);

        // ContentValues: DISPLAY_NAME, MIME_TYPE, IS_PENDING=1 (+ RELATIVE_PATH on API 29+).
        let values = ndk_utils::new_object!(env, "android/content/ContentValues", "()V");
        let put_str = |key: &str, val: &str| {
            let k = new_string(env, key);
            let v = new_string(env, val);
            ndk_utils::call_void_method!(
                env,
                values,
                "put",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                k,
                v
            );
        };
        put_str("_display_name", name);
        put_str("mime_type", "image/jpeg");
        if sdk >= 29 {
            put_str("relative_path", "Pictures/OSHI HOP");
        }
        let one = ndk_utils::new_object!(env, "java/lang/Integer", "(I)V", 1);
        let pending_key = new_string(env, "is_pending");
        ndk_utils::call_void_method!(
            env,
            values,
            "put",
            "(Ljava/lang/String;Ljava/lang/Integer;)V",
            pending_key,
            one
        );

        let uri = ndk_utils::call_object_method!(
            env,
            cr,
            "insert",
            "(Landroid/net/Uri;Landroid/content/ContentValues;)Landroid/net/Uri;",
            images_uri,
            values
        );
        if uri.is_null() {
            return err("share: MediaStore insert failed");
        }

        // Write the JPEG through the returned content URI.
        let stream = ndk_utils::call_object_method!(
            env,
            cr,
            "openOutputStream",
            "(Landroid/net/Uri;)Ljava/io/OutputStream;",
            uri
        );
        if stream.is_null() {
            return err("share: cannot open the media stream");
        }
        let arr = (**env).NewByteArray.unwrap()(env, jpeg.len() as i32);
        (**env).SetByteArrayRegion.unwrap()(env, arr, 0, jpeg.len() as i32, jpeg.as_ptr() as _);
        ndk_utils::call_void_method!(env, stream, "write", "([B)V", arr);
        ndk_utils::call_void_method!(env, stream, "close", "()V");
        if has_exception(env) {
            return err("share: writing the image failed");
        }

        // Publish the row (IS_PENDING=0).
        let done = ndk_utils::new_object!(env, "android/content/ContentValues", "()V");
        let zero = ndk_utils::new_object!(env, "java/lang/Integer", "(I)V", 0);
        let done_key = new_string(env, "is_pending");
        ndk_utils::call_void_method!(
            env,
            done,
            "put",
            "(Ljava/lang/String;Ljava/lang/Integer;)V",
            done_key,
            zero
        );
        ndk_utils::call_int_method!(
            env,
            cr,
            "update",
            "(Landroid/net/Uri;Landroid/content/ContentValues;Ljava/lang/String;[Ljava/lang/String;)I",
            uri,
            done,
            std::ptr::null::<ndk_sys::jstring>(),
            std::ptr::null_mut::<ndk_sys::jobjectArray>()
        );

        // ACTION_SEND with the content URI, wrapped in a chooser ("where to share").
        let action = new_string(env, "android.intent.action.SEND");
        let intent = ndk_utils::new_object!(
            env,
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            action
        );
        let mime = new_string(env, "image/jpeg");
        ndk_utils::call_void_method!(env, intent, "setType", "(Ljava/lang/String;)V", mime);
        let extra = new_string(env, "android.intent.extra.STREAM");
        ndk_utils::call_void_method!(
            env,
            intent,
            "putExtra",
            "(Ljava/lang/String;Landroid/os/Parcelable;)Landroid/content/Intent;",
            extra,
            uri
        );
        // FLAG_GRANT_READ_URI_PERMISSION so the receiving app can read the URI.
        ndk_utils::call_void_method!(env, intent, "addFlags", "(I)Landroid/content/Intent;", 1);
        let intent_class = find_class(env, "android/content/Intent");
        let chooser_mid = static_method_id(
            env,
            intent_class,
            "createChooser",
            "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
        );
        let title = new_string(env, "SHARE SCREENSHOT");
        let chooser =
            (**env).CallStaticObjectMethod.unwrap()(env, intent_class, chooser_mid, intent, title);
        if chooser.is_null() {
            return err("share: no chooser");
        }
        ndk_utils::call_void_method!(
            env,
            activity,
            "startActivity",
            "(Landroid/content/Intent;)V",
            chooser
        );
        if has_exception(env) {
            return err("share: startActivity failed");
        }
        Ok(format!("SHARING {name}"))
    }
}
