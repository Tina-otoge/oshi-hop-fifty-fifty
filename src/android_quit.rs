//! Android QUIT: ask `MainActivity.oshiQuit` (android/main_activity_inject.java) to
//! finish the activity. Ending the game loop alone leaves the app open on a black screen.

use std::ffi::CStr;

use macroquad::miniquad::native::android;

/// Close the app's activity. Failures are logged; the loop has ended either way.
pub fn finish_activity() {
    const METHOD: &CStr = c"oshiQuit";
    const SIG: &CStr = c"()V";
    // SAFETY: miniquad sets ACTIVITY (a global ref) before user code runs; the env is
    // attached to this thread, the class local ref is released, and any Java exception
    // is cleared before returning.
    unsafe {
        let activity = android::ACTIVITY;
        if activity.is_null() {
            return;
        }
        let env = android::attach_jni_env();
        let class = (**env).GetObjectClass.unwrap()(env, activity);
        let method = (**env).GetMethodID.unwrap()(env, class, METHOD.as_ptr(), SIG.as_ptr());
        (**env).DeleteLocalRef.unwrap()(env, class);
        if !method.is_null() {
            (**env).CallVoidMethod.unwrap()(env, activity, method);
        }
        if (**env).ExceptionCheck.unwrap()(env) != 0 {
            (**env).ExceptionClear.unwrap()(env);
            eprintln!("quit: oshiQuit failed");
        }
    }
}
