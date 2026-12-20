//! Android half of the result-screen screenshot (see src/shot.rs): hand the JPEG to
//! `MainActivity.oshiShareJpeg` (android/main_activity_inject.java), which writes it to
//! MediaStore and, on the UI thread, opens the share chooser (SHARE) or puts its content
//! URI on the clipboard (COPY). Java does the work so any failure there is caught and
//! toasted instead of taking the game down.

use std::ffi::CStr;

use macroquad::miniquad::native::android::{self, ndk_sys};

type Env = *mut ndk_sys::JNIEnv;

/// `oshiShareJpeg` return values.
const STARTED: i32 = 1;
const ASKED_PERMISSION: i32 = 2;

/// Clear a pending Java exception; true if there was one.
fn take_exception(env: Env) -> bool {
    // SAFETY: env is a live JNIEnv attached to this thread.
    unsafe {
        let pending = (**env).ExceptionCheck.unwrap()(env) != 0;
        if pending {
            (**env).ExceptionClear.unwrap()(env);
        }
        pending
    }
}

/// Queue the share of `jpeg` named `name`. Ok carries the toast line.
pub fn share_jpeg(jpeg: &[u8], name: &str) -> Result<String, String> {
    hand_over(jpeg, name, false).map(|asked| {
        if asked {
            "GRANT STORAGE, THEN TAP SHARE AGAIN".to_string()
        } else {
            format!("SHARING {name}")
        }
    })
}

/// Save `jpeg` named `name` and put it on the clipboard. Ok carries the toast line.
pub fn copy_jpeg(jpeg: &[u8], name: &str) -> Result<String, String> {
    hand_over(jpeg, name, true).map(|asked| {
        if asked {
            "GRANT STORAGE, THEN TAP COPY AGAIN".to_string()
        } else {
            format!("COPIED {name}")
        }
    })
}

/// Call `oshiShareJpeg`; Ok(true) when it asked for the storage permission instead.
fn hand_over(jpeg: &[u8], name: &str, copy: bool) -> Result<bool, String> {
    const METHOD: &CStr = c"oshiShareJpeg";
    const SIG: &CStr = c"([BLjava/lang/String;Z)I";
    let c_name = std::ffi::CString::new(name).map_err(|_| "share: bad file name".to_string())?;
    let len = i32::try_from(jpeg.len()).map_err(|_| "share: image too big".to_string())?;
    // SAFETY: miniquad sets ACTIVITY (a global ref) before user code runs; every call
    // uses the activity or objects created here on this thread, null-checked, and the
    // local refs are released before returning.
    unsafe {
        let activity = android::ACTIVITY;
        if activity.is_null() {
            return Err("share: no activity".to_string());
        }
        let env: Env = android::attach_jni_env();
        let class = (**env).GetObjectClass.unwrap()(env, activity);
        let method = (**env).GetMethodID.unwrap()(env, class, METHOD.as_ptr(), SIG.as_ptr());
        (**env).DeleteLocalRef.unwrap()(env, class);
        if method.is_null() || take_exception(env) {
            return Err("share: oshiShareJpeg is missing from MainActivity".to_string());
        }
        let bytes = (**env).NewByteArray.unwrap()(env, len);
        if bytes.is_null() || take_exception(env) {
            return Err("share: out of memory".to_string());
        }
        (**env).SetByteArrayRegion.unwrap()(env, bytes, 0, len, jpeg.as_ptr().cast());
        let jname = (**env).NewStringUTF.unwrap()(env, c_name.as_ptr());
        // Varargs promote a jboolean to int.
        let copy = std::ffi::c_uint::from(copy);
        let result = (**env).CallIntMethod.unwrap()(env, activity, method, bytes, jname, copy);
        (**env).DeleteLocalRef.unwrap()(env, bytes);
        (**env).DeleteLocalRef.unwrap()(env, jname);
        if take_exception(env) {
            return Err("share: could not start".to_string());
        }
        match result {
            STARTED => Ok(false),
            ASKED_PERMISSION => Ok(true),
            _ => Err("share: could not start".to_string()),
        }
    }
}
