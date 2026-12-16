//! Result-screen screenshots: the SCREENSHOT button on the game-over panel captures the
//! framebuffer as a JPEG and hands it to the platform — saved into the current directory
//! on desktop, a browser download on the web build, the system share sheet on Android.
//! Filename: `oshihop-{height}m-{YYYY-MM-DD_HH-mm-ss}.jpg` (timestamp in UTC).

use macroquad::texture::get_screen_data;

/// JPEG quality (0..=100) for saved screenshots.
const JPEG_QUALITY: u8 = 90;

/// Capture the current framebuffer and encode it as JPEG bytes. `get_screen_data` rows
/// are bottom-up (see `Image::export_png`, which flips the same way), so flip them here.
pub fn encode_screen() -> Option<Vec<u8>> {
    let img = get_screen_data();
    let w = img.width as usize;
    let h = img.height as usize;
    let row = w * 4;
    let mut rgba = vec![0u8; row * h];
    for y in 0..h {
        rgba[y * row..(y + 1) * row].copy_from_slice(&img.bytes[(h - y - 1) * row..(h - y) * row]);
    }
    let mut out = Vec::with_capacity(row * h / 8 + 1024);
    jpeg_encoder::Encoder::new(&mut out, JPEG_QUALITY)
        .encode(&rgba, img.width, img.height, jpeg_encoder::ColorType::Rgba)
        .ok()?;
    Some(out)
}

/// `oshihop-{height}m-{YYYY-MM-DD_HH-mm-ss}.jpg`, timestamped in UTC.
pub fn file_name(height_m: u32) -> String {
    let (y, mo, d, hh, mi, ss) = civil_from_unix(now_unix_secs());
    format!("oshihop-{height_m}m-{y:04}-{mo:02}-{d:02}_{hh:02}-{mi:02}-{ss:02}.jpg")
}

#[cfg(not(target_arch = "wasm32"))]
fn now_unix_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// wasm has no SystemTime (it panics); miniquad's date::now() is JS Date there.
#[cfg(target_arch = "wasm32")]
fn now_unix_secs() -> u64 {
    macroquad::miniquad::date::now() as u64
}

/// Unix seconds -> (year, month, day, hour, minute, second) in UTC.
fn civil_from_unix(secs: u64) -> (u32, u32, u32, u32, u32, u32) {
    let days = (secs / 86_400) as i64;
    let rem = (secs % 86_400) as u32;
    let (y, m, d) = civil_from_days(days);
    (y, m, d, rem / 3_600, (rem % 3_600) / 60, rem % 60)
}

/// Days since 1970-01-01 -> (year, month, day), proleptic Gregorian (Howard Hinnant's
/// civil_from_days).
fn civil_from_days(z: i64) -> (u32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as u32, m as u32, d as u32)
}

/// Encode the screen and save/share it. Ok carries the toast line to show.
pub fn save_screenshot(height_m: u32) -> Result<String, String> {
    let name = file_name(height_m);
    let jpeg = encode_screen().ok_or_else(|| "framebuffer capture failed".to_string())?;
    save_bytes(&jpeg, &name)
}

/// Desktop: save into the current working directory.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn save_bytes(bytes: &[u8], name: &str) -> Result<String, String> {
    std::fs::write(name, bytes).map_err(|e| format!("{name}: {e}"))?;
    Ok(format!("SAVED {name}"))
}

/// Web: hand the bytes to the browser as a download (web/oshi_download.js plugin).
#[cfg(target_arch = "wasm32")]
fn save_bytes(bytes: &[u8], name: &str) -> Result<String, String> {
    if crate::web::download(bytes, name) {
        Ok(format!("DOWNLOADING {name}"))
    } else {
        Err("browser download failed".to_string())
    }
}

/// Android: MediaStore insert + share-sheet chooser.
#[cfg(target_os = "android")]
fn save_bytes(bytes: &[u8], name: &str) -> Result<String, String> {
    crate::android_share::share_jpeg(bytes, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_match_known_unix_times() {
        assert_eq!(civil_from_unix(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(civil_from_unix(86_399), (1970, 1, 1, 23, 59, 59));
        assert_eq!(civil_from_unix(86_400), (1970, 1, 2, 0, 0, 0));
        // 2000-02-29 (leap day) and 2038-01-19 03:14:07 (i32::MAX).
        assert_eq!(civil_from_unix(951_782_400), (2000, 2, 29, 0, 0, 0));
        assert_eq!(civil_from_unix(2_147_483_647), (2038, 1, 19, 3, 14, 7));
        // 2024-12-31 23:59:59 UTC.
        assert_eq!(civil_from_unix(1_735_689_599), (2024, 12, 31, 23, 59, 59));
    }

    #[test]
    fn file_name_has_height_and_utc_timestamp() {
        let name = file_name(4000);
        assert!(name.starts_with("oshihop-4000m-"), "{name}");
        assert!(name.ends_with(".jpg"), "{name}");
        let stamp = &name["oshihop-4000m-".len()..name.len() - ".jpg".len()];
        // YYYY-MM-DD_HH-mm-ss
        assert_eq!(stamp.len(), 19, "{stamp}");
        assert_eq!(stamp.as_bytes()[4], b'-');
        assert_eq!(stamp.as_bytes()[7], b'-');
        assert_eq!(stamp.as_bytes()[10], b'_');
        assert_eq!(stamp.as_bytes()[13], b'-');
        assert_eq!(stamp.as_bytes()[16], b'-');
    }
}
