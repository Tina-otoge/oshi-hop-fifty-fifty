//! Result-screen screenshots: the game-over panel's SAVE/COPY buttons (SHARE on Android)
//! capture the framebuffer and hand it to the platform — saved into the current directory
//! on desktop, a browser download on the web build, the system share sheet on Android, and
//! the system clipboard for COPY. Filename: `oshihop-{height}m-{YYYY-MM-DD_HH-mm-ss}.jpg`
//! (timestamp in UTC).

use macroquad::texture::get_screen_data;

/// JPEG quality (0..=100) for saved screenshots.
const JPEG_QUALITY: u8 = 90;

/// What the result screen asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    /// Save the file (desktop/web) or open the share sheet (Android).
    Save,
    /// Copy the image to the clipboard (PC/web only).
    Copy,
}

/// A pending screenshot request from the result screen.
#[derive(Clone, Copy, Debug)]
pub struct ShotRequest {
    pub height_m: u32,
    pub kind: ShotKind,
}

/// Pixel crop `(x, y, w, h)` of the letterboxed game view inside a `win_w x win_h`
/// framebuffer (top-down rows), so bars around the game are not captured.
fn game_crop(win_w: usize, win_h: usize) -> (usize, usize, usize, usize) {
    let vp =
        crate::render::letterbox_viewport(macroquad::math::Vec2::new(win_w as f32, win_h as f32));
    let x = (vp.x.round() as usize).min(win_w);
    let y = (vp.y.round() as usize).min(win_h);
    (
        x,
        y,
        (vp.w.round() as usize).min(win_w - x),
        (vp.h.round() as usize).min(win_h - y),
    )
}

/// Capture the game view of the framebuffer as top-down RGBA pixels. `get_screen_data`
/// rows are bottom-up (see `Image::export_png`, which flips the same way), so flip them.
pub fn capture_rgba() -> Option<(u16, u16, Vec<u8>)> {
    let img = get_screen_data();
    let (fw, fh) = (img.width as usize, img.height as usize);
    let (cx, cy, cw, ch) = game_crop(fw, fh);
    if cw == 0 || ch == 0 {
        return None;
    }
    let mut rgba = vec![0u8; cw * ch * 4];
    for y in 0..ch {
        let src = (fh - 1 - (cy + y)) * fw * 4 + cx * 4;
        rgba[y * cw * 4..(y + 1) * cw * 4].copy_from_slice(&img.bytes[src..src + cw * 4]);
    }
    Some((cw as u16, ch as u16, rgba))
}

/// Encode the captured frame as JPEG bytes.
fn encode_jpeg(w: u16, h: u16, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(rgba.len() / 8 + 1024);
    jpeg_encoder::Encoder::new(&mut out, JPEG_QUALITY)
        .encode(rgba, w, h, jpeg_encoder::ColorType::Rgba)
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

/// Save/share one screenshot of the result screen. Ok carries the toast line to show.
pub fn save_screenshot(height_m: u32) -> Result<String, String> {
    let name = file_name(height_m);
    let (w, h, rgba) = capture_rgba().ok_or_else(|| "framebuffer capture failed".to_string())?;
    let jpeg = encode_jpeg(w, h, &rgba).ok_or_else(|| "JPEG encode failed".to_string())?;
    save_bytes(&jpeg, &name)
}

/// Copy one screenshot of the result screen to the clipboard. Ok carries the toast line.
pub fn copy_screenshot(height_m: u32) -> Result<String, String> {
    let name = file_name(height_m);
    let (w, h, rgba) = capture_rgba().ok_or_else(|| "framebuffer capture failed".to_string())?;
    copy_image(w, h, &rgba, &name)
}

/// Desktop: save into the current working directory.
#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn save_bytes(bytes: &[u8], name: &str) -> Result<String, String> {
    std::fs::write(name, bytes).map_err(|e| format!("{name}: {e}"))?;
    Ok(format!("SAVED {name}"))
}

/// Web: hand the bytes to the browser as a download (web/oshi_clipboard.js's sibling
/// plugin web/oshi_download.js).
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

/// Desktop clipboard: raw RGBA via arboard (it converts to the platform image format).
#[cfg(all(not(target_arch = "wasm32"), not(target_os = "android")))]
fn copy_image(w: u16, h: u16, rgba: &[u8], name: &str) -> Result<String, String> {
    use arboard::{Clipboard, ImageData};
    let mut clipboard = Clipboard::new().map_err(|e| format!("clipboard: {e}"))?;
    let image = ImageData {
        width: w as usize,
        height: h as usize,
        bytes: std::borrow::Cow::Borrowed(rgba),
    };
    clipboard
        .set_image(image)
        .map_err(|e| format!("clipboard: {e}"))?;
    Ok(format!("COPIED {name}"))
}

/// Web clipboard: PNG (the only image type ClipboardItem accepts) through the
/// oshi_clipboard JS plugin.
#[cfg(target_arch = "wasm32")]
fn copy_image(w: u16, h: u16, rgba: &[u8], name: &str) -> Result<String, String> {
    use image::ImageEncoder;
    let mut png = Vec::with_capacity(rgba.len() / 4 + 1024);
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(rgba, u32::from(w), u32::from(h), image::ColorType::Rgba8)
        .map_err(|e| format!("png: {e}"))?;
    if crate::web::clipboard_copy(&png) {
        Ok(format!("COPIED {name}"))
    } else {
        Err("clipboard unavailable (needs a secure context and a user gesture)".to_string())
    }
}

/// Android has no COPY button; unreachable, kept so the match in app.rs is total.
#[cfg(target_os = "android")]
fn copy_image(_w: u16, _h: u16, _rgba: &[u8], _name: &str) -> Result<String, String> {
    Err("copy is not available on this platform".to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn game_crop_drops_the_letterbox_bars() {
        // Wide window: bars left and right of the 480x800 view.
        assert_eq!(game_crop(1600, 800), (560, 0, 480, 800));
        // Exact fit and a 2x window.
        assert_eq!(game_crop(480, 800), (0, 0, 480, 800));
        assert_eq!(game_crop(960, 1600), (0, 0, 960, 1600));
        // Tall window: bars above and below.
        assert_eq!(game_crop(480, 1000), (0, 100, 480, 800));
    }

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
