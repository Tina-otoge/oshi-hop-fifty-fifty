//! localStorage bridge for the wasm build, backed by the `web/oshi_storage.js`
//! miniquad plugin (protocol documented there and in `.agent/PLAN.md`).

#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn oshi_storage_get(key: *const u8, key_len: u32, out: *mut u8, out_cap: u32) -> i32;
    fn oshi_storage_set(key: *const u8, key_len: u32, val: *const u8, val_len: u32) -> i32;
    fn oshi_download(data: *const u8, data_len: u32, name: *const u8, name_len: u32) -> i32;
    fn oshi_clipboard_copy(data: *const u8, data_len: u32) -> i32;
    fn oshi_utc_offset_minutes(unix_secs: f64) -> i32;
}

#[unsafe(no_mangle)]
pub extern "C" fn oshi_storage_crate_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn oshi_download_crate_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn oshi_clipboard_crate_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn oshi_clock_crate_version() -> u32 {
    1
}

/// Must match `NO_OFFSET` in web/oshi_clock.js.
const NO_OFFSET: i32 = i32::MIN;

/// Minutes east of UTC of the browser's timezone at `unix` (web/oshi_clock.js plugin).
pub fn utc_offset_minutes(unix: u64) -> Option<i32> {
    // SAFETY: plain number in, plain number out; no memory is shared.
    let minutes = unsafe { oshi_utc_offset_minutes(unix as f64) };
    (minutes != NO_OFFSET).then_some(minutes)
}

const INITIAL_CAP: usize = 16 * 1024;

fn get_with(key: &[u8], out: &mut [u8]) -> i32 {
    // SAFETY: the pointers come from live slices and the lengths describe them;
    // JS never keeps them past the call (it rebuilds its views each time).
    unsafe {
        oshi_storage_get(
            key.as_ptr(),
            key.len() as u32,
            out.as_mut_ptr(),
            out.len() as u32,
        )
    }
}

/// Stored value for `key`, or `None` when it is missing or storage is unavailable.
pub fn storage_get(key: &str) -> Option<String> {
    let mut buf = vec![0u8; INITIAL_CAP];
    let n = get_with(key.as_bytes(), &mut buf);
    if n < 0 {
        return None;
    }
    let n = n as usize;
    if n > buf.len() {
        buf.resize(n, 0);
        if get_with(key.as_bytes(), &mut buf) < 0 {
            return None;
        }
    }
    buf.truncate(n);
    String::from_utf8(buf).ok()
}

/// Persist `value` under `key`; false on quota errors or unavailable storage.
pub fn storage_set(key: &str, value: &str) -> bool {
    let key = key.as_bytes();
    let value = value.as_bytes();
    // SAFETY: same as `get_with`; the JS side copies the bytes into a JS string.
    unsafe {
        oshi_storage_set(
            key.as_ptr(),
            key.len() as u32,
            value.as_ptr(),
            value.len() as u32,
        ) == 1
    }
}

/// Trigger a browser download of `bytes` as `name` (web/oshi_download.js plugin);
/// false when the page could not start it.
pub fn download(bytes: &[u8], name: &str) -> bool {
    let name = name.as_bytes();
    // SAFETY: the pointers come from live slices and the lengths describe them;
    // JS copies the bytes synchronously before any call that may grow memory.
    unsafe {
        oshi_download(
            bytes.as_ptr(),
            bytes.len() as u32,
            name.as_ptr(),
            name.len() as u32,
        ) == 1
    }
}

/// Copy a PNG image to the system clipboard (web/oshi_clipboard.js plugin); false when
/// the browser refused (no clipboard permission, insecure context, no gesture).
pub fn clipboard_copy(png: &[u8]) -> bool {
    // SAFETY: same as `download`; JS copies the bytes synchronously.
    unsafe { oshi_clipboard_copy(png.as_ptr(), png.len() as u32) == 1 }
}
