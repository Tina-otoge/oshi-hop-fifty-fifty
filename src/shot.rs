//! Result-screen screenshots: the game-over panel's SAVE/COPY buttons (SHARE/COPY on
//! Android) capture the framebuffer and hand it to the platform — saved into the current
//! directory on desktop, a browser download on the web build, the system share sheet on
//! Android, and the system clipboard for COPY (on Android a MediaStore content URI). Filename: `oshihop-{height}m-{YYYY-MM-DD_HH-mm-ss}.jpg`
//! (timestamp in UTC).

use macroquad::texture::Image;

/// JPEG quality (0..=100) for saved screenshots.
const JPEG_QUALITY: u8 = 90;

/// What the result screen asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShotKind {
    /// Save the file (desktop/web) or open the share sheet (Android).
    Save,
    /// Copy the image to the clipboard.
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

/// The framebuffer, rows bottom-up.
#[cfg(not(target_os = "android"))]
fn screen_pixels() -> Image {
    macroquad::texture::get_screen_data()
}

/// Android: read the window's framebuffer directly. `get_screen_data` copies it into an
/// RGBA texture with glCopyTexImage2D, which GLES refuses when the window surface has no
/// alpha channel; the capture then showed the untouched texture's stale GPU memory.
#[cfg(target_os = "android")]
fn screen_pixels() -> Image {
    use macroquad::miniquad::gl;
    // SAFETY: called on the GL thread between frames; flushing first puts this frame's
    // batched draws into the default framebuffer, which glReadPixels fills `bytes` from.
    unsafe {
        macroquad::window::get_internal_gl().flush();
    }
    let (w, h) = macroquad::miniquad::window::screen_size();
    let (w, h) = (w as usize, h as usize);
    let mut bytes = vec![0u8; w * h * 4];
    // SAFETY: as above; `bytes` holds exactly w * h RGBA pixels.
    unsafe {
        gl::glBindFramebuffer(gl::GL_FRAMEBUFFER, 0);
        gl::glReadPixels(
            0,
            0,
            w as i32,
            h as i32,
            gl::GL_RGBA,
            gl::GL_UNSIGNED_BYTE,
            bytes.as_mut_ptr().cast(),
        );
    }
    Image {
        width: w as u16,
        height: h as u16,
        bytes,
    }
}

/// Capture the game view of the framebuffer as top-down RGBA pixels. Framebuffer rows are
/// bottom-up (see `Image::export_png`, which flips the same way), so flip them.
pub fn capture_rgba() -> Option<(u16, u16, Vec<u8>)> {
    let img = screen_pixels();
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
    let (y, mo, d, hh, mi, ss) = crate::clock::civil_from_unix(crate::clock::now_unix_secs());
    format!("oshihop-{height_m}m-{y:04}-{mo:02}-{d:02}_{hh:02}-{mi:02}-{ss:02}.jpg")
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

/// Android clipboard: the JPEG goes to MediaStore and its content URI onto the clipboard
/// (Android clips carry images as URIs, not bytes).
#[cfg(target_os = "android")]
fn copy_image(w: u16, h: u16, rgba: &[u8], name: &str) -> Result<String, String> {
    let jpeg = encode_jpeg(w, h, rgba).ok_or_else(|| "JPEG encode failed".to_string())?;
    crate::android_share::copy_jpeg(&jpeg, name)
}

#[cfg(test)]
mod tests {
    #[test]
    fn game_crop_drops_the_letterbox_bars() {
        // Wide window: bars left and right of the 480x1040 view.
        assert_eq!(game_crop(1600, 1040), (560, 0, 480, 1040));
        // Exact fit and a 2x window.
        assert_eq!(game_crop(480, 1040), (0, 0, 480, 1040));
        assert_eq!(game_crop(960, 2080), (0, 0, 960, 2080));
        // Tall window: bars above and below.
        assert_eq!(game_crop(480, 1240), (0, 100, 480, 1040));
    }

    use super::*;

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
