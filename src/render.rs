//! Procedural rendering on macroquad: palette, fonts/text, UI shapes, letterboxed 480x800
//! camera, characters, cosmetics, platforms and background. Everything draws into the
//! current camera; call `begin_logical` once per frame before drawing game/UI content.

pub mod app_icon;
pub mod background;
pub mod banner;
pub mod characters;
pub mod cosmetics;
pub mod gallery;
pub mod glyphs;
pub mod hats;
pub mod icons;
pub mod invert;
pub mod logo;
pub mod palette;
pub mod platforms;
pub mod roster_shot;
pub mod shapes;
mod sketch;
pub mod trail_paths;

use std::sync::atomic::{AtomicU32, Ordering};

use macroquad::camera::{Camera2D, set_camera, set_default_camera};
use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};
use macroquad::window::{clear_background, screen_height, screen_width};

pub use background::{draw_background, draw_background_id, draw_background_in};
pub use characters::{Pose, draw_character, draw_character_outfit};
pub use cosmetics::{
    SkinColors, TrailPoint, TrailStyle, draw_trail_particle, skin_colors, trail_spec,
};
pub use glyphs::{COIN, Font};
pub use platforms::{PlatformLook, draw_platform, draw_platform_faded};
pub use shapes::{
    Affine, Mesh, circle, fill_rect, fill_rounded_rect, line, panel, panel_colored, pill, polygon,
    rounded_rect, v2,
};

pub const LOGICAL_W: f32 = 480.0;
/// The fixed canvas (2:1, close to modern phones and short enough for a 1080p desktop
/// window), letterboxed on other screens.
pub const LOGICAL_H: f32 = 960.0;
/// Height the layouts were first drawn for; `EXTRA_H` is what each screen spreads into
/// (bottom bars move down by it, centered blocks by half of it).
pub const BASE_H: f32 = 800.0;
pub const EXTRA_H: f32 = LOGICAL_H - BASE_H;

const REGULAR_TTF: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Regular.ttf");
const BOLD_TTF: &[u8] = include_bytes!("../assets/fonts/LiberationSans-Bold.ttf");
const KAOMOJI_TTF: &[u8] = include_bytes!("../assets/fonts/NotoSansJP-Kaomoji-Bold.ttf");

/// Embedded Liberation Sans (DESIGN §6.2) plus the kaomoji font subset for danmaku
/// lines with Japanese glyphs. Handles into the shared glyph cache (`glyphs`).
#[derive(Clone)]
pub struct Fonts {
    pub regular: Font,
    pub bold: Font,
    /// Noto Sans JP Bold subset (ASCII, Latin-1 and the glyphs in
    /// `assets/fonts/kaomoji-glyphs.txt`), used for kaomoji chat lines only.
    pub kaomoji: Font,
}

impl Fonts {
    pub fn load() -> Result<Fonts, String> {
        Ok(Fonts {
            regular: glyphs::load(REGULAR_TTF)?,
            bold: glyphs::load(BOLD_TTF)?,
            kaomoji: glyphs::load(KAOMOJI_TTF)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Liberation Sans cap height as a fraction of the font size.
pub const CAP_HEIGHT: f32 = 0.73;

/// Screen pixels per logical pixel, updated by `begin_logical` (keeps text crisp).
static PIXEL_SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000);

fn pixel_scale() -> f32 {
    f32::from_bits(PIXEL_SCALE.load(Ordering::Relaxed)).max(0.25)
}

/// Glyphs up to this many physical px are rasterized at their exact size.
const EXACT_GLYPH_PX: f32 = 32.0;
/// Ratio between neighbouring raster sizes above [`EXACT_GLYPH_PX`].
const GLYPH_STEP: f32 = 1.08;
/// Largest glyph raster; bigger text is scaled up from it.
const MAX_GLYPH_PX: f32 = 192.0;

/// Physical pixel size to rasterize glyphs at for text `target_px` tall on screen.
/// macroquad caches every (char, size) pair in a grow-only atlas and re-uploads the whole
/// atlas texture for each new glyph, so animated sizes (the combo pulse) must land on a
/// few raster sizes: unquantized, a phone's atlas grew to 16384 px and stalled every frame.
pub fn glyph_raster_px(target_px: f32) -> f32 {
    let t = target_px.max(1.0);
    if t <= EXACT_GLYPH_PX {
        return t.round().max(1.0);
    }
    let k = ((t / EXACT_GLYPH_PX).ln() / GLYPH_STEP.ln() - 1e-3).ceil();
    (EXACT_GLYPH_PX * GLYPH_STEP.powf(k))
        .ceil()
        .min(MAX_GLYPH_PX)
}

/// Raster size (px) of text `size` logical px tall, and the logical size of one raster px.
fn raster(size: f32) -> (u16, f32) {
    let px = glyph_raster_px(size * pixel_scale()).clamp(1.0, 512.0);
    (px as u16, size / px)
}

/// Advance width of `s` in logical pixels.
pub fn text_width(font: &Font, s: &str, size: f32) -> f32 {
    let (px, scale) = raster(size);
    glyphs::width(*font, s, px, scale)
}

/// Rasterize `s` at `size` ahead of time, so drawing it later uploads nothing.
pub fn warm_text(font: &Font, s: &str, size: f32) {
    glyphs::warm(*font, s, raster(size).0);
}

/// Outline stamps around the origin (`steps` offsets at distance `t`) plus the fill.
fn outline_stamps(color: Color, outline: Option<(Color, f32)>, rot: f32) -> Vec<(Vec2, Color)> {
    let mut stamps = Vec::with_capacity(13);
    if let Some((oc, t)) = outline {
        let steps = if t > 1.5 { 12 } else { 8 };
        let (sin, cos) = rot.sin_cos();
        for i in 0..steps {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            let (ox, oy) = (a.cos() * t, a.sin() * t);
            // The outline offset turns with the text so the stamp follows the tilt.
            stamps.push((Vec2::new(ox * cos - oy * sin, ox * sin + oy * cos), oc));
        }
    }
    stamps.push((Vec2::ZERO, color));
    stamps
}

/// Draw `s` with its horizontal anchor at `pos.x` (per `align`) and the top of its capital
/// letters at `pos.y`. `outline` = (color, thickness) draws a stamped outline behind.
/// Returns the approximate drawn box (cap top to baseline).
pub fn draw_text(
    font: &Font,
    s: &str,
    size: f32,
    pos: Vec2,
    color: Color,
    align: Align,
    outline: Option<(Color, f32)>,
) -> Rect {
    let (px, scale) = raster(size);
    let w = glyphs::width(*font, s, px, scale);
    let x = match align {
        Align::Left => pos.x,
        Align::Center => pos.x - w / 2.0,
        Align::Right => pos.x - w,
    };
    let base = pos.y + size * CAP_HEIGHT;
    let stamps = outline_stamps(color, outline, 0.0);
    glyphs::draw(*font, s, px, scale, v2(x, base), 0.0, &stamps);
    Rect::new(x, pos.y, w, size * CAP_HEIGHT)
}

/// Like [`draw_text`], but centered on `pos` and rotated `rot_deg` around that center
/// (used by the logo wordmark's per-letter tilt). The outline stamp rotates with the text.
pub fn draw_text_rot(
    font: &Font,
    s: &str,
    size: f32,
    pos: Vec2,
    color: Color,
    rot_deg: f32,
    outline: Option<(Color, f32)>,
) -> Rect {
    let (px, scale) = raster(size);
    let w = glyphs::width(*font, s, px, scale);
    let cap = size * CAP_HEIGHT;
    draw_centered(
        *font,
        s,
        px,
        scale,
        w,
        cap,
        pos,
        rot_deg,
        &outline_stamps(color, outline, rot_deg.to_radians()),
    );
    Rect::new(pos.x - w / 2.0, pos.y, w, cap)
}

/// Text `w` wide and `cap` tall, centered horizontally on `c.x` with its cap top at `c.y`,
/// rotated `rot_deg` about the middle of the capitals.
#[allow(clippy::too_many_arguments)]
fn draw_centered(
    font: Font,
    s: &str,
    px: u16,
    scale: f32,
    w: f32,
    cap: f32,
    c: Vec2,
    rot_deg: f32,
    stamps: &[(Vec2, Color)],
) {
    let rot = rot_deg.to_radians();
    let (sin, cos) = rot.sin_cos();
    let (dx, dy) = (w / 2.0, -cap / 2.0);
    let origin = v2(
        c.x - (dx * cos - dy * sin),
        c.y + cap / 2.0 - (dx * sin + dy * cos),
    );
    glyphs::draw(font, s, px, scale, origin, rot, stamps);
}

/// Big display text centered on `c`, rasterized at `size` and drawn `zoom` times bigger,
/// rotated `rot_deg`. Pops and pulses animate `zoom`, never `size`, so they reuse the same
/// cached glyphs instead of rasterizing new ones every frame.
pub fn draw_display(
    font: &Font,
    s: &str,
    size: f32,
    zoom: f32,
    c: Vec2,
    color: Color,
    rot_deg: f32,
) {
    let (px, scale) = raster(size);
    let scale = scale * zoom;
    let w = glyphs::width(*font, s, px, scale);
    let cap = size * zoom * CAP_HEIGHT;
    // `draw_centered` takes the cap top; shift so `c` is the middle of the capitals.
    let top_center = v2(c.x, c.y - cap / 2.0);
    draw_centered(
        *font,
        s,
        px,
        scale,
        w,
        cap,
        top_center,
        rot_deg,
        &glyphs::solid(color),
    );
}

/// Money icon: a gold coin centered on `c`, sized for text `size` px tall.
pub fn money_icon(c: Vec2, size: f32) {
    icons::coin(c, size * 1.1, palette::GOLD);
}

/// Center `s` inside `rect` both horizontally and vertically (cap-height based).
pub fn text_in_rect(font: &Font, s: &str, size: f32, rect: Rect, color: Color) -> Rect {
    let cy = rect.y + rect.h / 2.0 - size * CAP_HEIGHT / 2.0;
    let pos = v2(rect.x + rect.w / 2.0, cy);
    draw_text(font, s, size, pos, color, Align::Center, None)
}

/// Greedy word wrap (ASCII copy). Returns the lines.
pub fn wrap_text(font: &Font, s: &str, size: f32, max_w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let candidate = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if !cur.is_empty() && text_width(font, &candidate, size) > max_w {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = candidate;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Letterboxed area (window units, y from top) that shows the 480x800 logical space.
pub fn letterbox_viewport(win: Vec2) -> Rect {
    if win.x <= 0.0 || win.y <= 0.0 {
        return Rect::new(0.0, 0.0, LOGICAL_W, LOGICAL_H);
    }
    let scale = (win.x / LOGICAL_W).min(win.y / LOGICAL_H);
    let (w, h) = (LOGICAL_W * scale, LOGICAL_H * scale);
    Rect::new((win.x - w) / 2.0, (win.y - h) / 2.0, w, h)
}

/// Map a window position (same units as `mouse_position()`) into logical 480x800 space.
/// Points in the letterbox bars land outside `0..480 x 0..800`; see `in_logical_bounds`.
pub fn window_to_logical(pos: Vec2, win: Vec2) -> Vec2 {
    let vp = letterbox_viewport(win);
    v2(
        (pos.x - vp.x) / vp.w * LOGICAL_W,
        (pos.y - vp.y) / vp.h * LOGICAL_H,
    )
}

/// `window_to_logical` for the current window (mouse / touch positions).
pub fn screen_to_logical(pos: Vec2) -> Vec2 {
    window_to_logical(pos, v2(screen_width(), screen_height()))
}

pub fn in_logical_bounds(p: Vec2) -> bool {
    (0.0..LOGICAL_W).contains(&p.x) && (0.0..LOGICAL_H).contains(&p.y)
}

/// Camera for the letterboxed logical space; `offset` shifts the view (screen shake).
pub fn logical_camera(offset: Vec2) -> Camera2D {
    logical_camera_h(offset, LOGICAL_H)
}

/// `logical_camera` for a logical space of custom height `h` (taller capture shots,
/// e.g. `--characters`, size the window to match).
pub fn logical_camera_h(offset: Vec2, h: f32) -> Camera2D {
    let win = v2(screen_width(), screen_height());
    let dpi = macroquad::miniquad::window::dpi_scale();
    let scale = (win.x / LOGICAL_W).min(win.y / h);
    let vp = Rect::new(
        (win.x - LOGICAL_W * scale) / 2.0,
        (win.y - h * scale) / 2.0,
        LOGICAL_W * scale,
        h * scale,
    );
    let gl_y = win.y - (vp.y + vp.h);
    Camera2D {
        target: v2(LOGICAL_W / 2.0 + offset.x, h / 2.0 + offset.y),
        zoom: v2(2.0 / LOGICAL_W, 2.0 / h),
        viewport: Some((
            (vp.x * dpi).round() as i32,
            (gl_y * dpi).round() as i32,
            (vp.w * dpi).round() as i32,
            (vp.h * dpi).round() as i32,
        )),
        ..Default::default()
    }
}

/// Clip subsequent drawing to a logical rect (None = full window). Uses macroquad's
/// scissor state, converted from logical space to window pixels.
pub fn set_scissor(logical: Option<Rect>) {
    let clip = logical.map(|r| {
        let win = v2(screen_width(), screen_height());
        let dpi = macroquad::miniquad::window::dpi_scale();
        let vp = letterbox_viewport(win);
        let sx = vp.w / LOGICAL_W;
        let sy = vp.h / LOGICAL_H;
        (
            ((vp.x + r.x * sx) * dpi).round() as i32,
            ((vp.y + r.y * sy) * dpi).round() as i32,
            (r.w * sx * dpi).round() as i32,
            (r.h * sy * dpi).round() as i32,
        )
    });
    // SAFETY: scissor only touches the draw-call state, which the next `gl.draw` reads.
    unsafe {
        macroquad::window::get_internal_gl().quad_gl.scissor(clip);
    }
}

/// Clear the window (letterbox bars) and switch to the logical camera for this frame.
pub fn begin_logical(offset: Vec2) {
    begin_logical_h(offset, LOGICAL_H);
}

/// `begin_logical` for a logical space of custom height `h`; the window is expected to
/// match the `h`-tall layout so nothing is letterboxed away.
pub fn begin_logical_h(offset: Vec2, h: f32) {
    set_default_camera();
    clear_background(palette::rgb(0x0B0A12));
    let win = v2(screen_width(), screen_height());
    let dpi = macroquad::miniquad::window::dpi_scale();
    let scale = (win.x / LOGICAL_W).min(win.y / h) * dpi;
    PIXEL_SCALE.store(scale.to_bits(), Ordering::Relaxed);
    set_camera(&logical_camera_h(offset, h));
}

/// Wide banner capture (`--banner-shot`): the logical world drawn rotated `rot_deg`
/// (degrees, macroquad's convention) around `target` at `z` window px per logical px,
/// filling the whole window (no letterbox viewport). Also updates the text pixel
/// scale for the zoom.
pub fn begin_banner(target: Vec2, z: f32, rot_deg: f32) {
    set_default_camera();
    clear_background(palette::rgb(0x0B0A12));
    let dpi = macroquad::miniquad::window::dpi_scale();
    PIXEL_SCALE.store((z * dpi).to_bits(), Ordering::Relaxed);
    let win = v2(screen_width(), screen_height());
    set_camera(&Camera2D {
        target,
        zoom: v2(2.0 * z / win.x, 2.0 * z / win.y),
        rotation: rot_deg,
        ..Default::default()
    });
}

/// Unrotated 1:1 window-space camera for banner overlays (the logo): the logical space
/// is the window itself, y down (the banner window runs at dpi 1).
pub fn begin_banner_ui() {
    let dpi = macroquad::miniquad::window::dpi_scale();
    PIXEL_SCALE.store(dpi.to_bits(), Ordering::Relaxed);
    let win = v2(screen_width(), screen_height());
    set_camera(&Camera2D {
        target: v2(win.x / 2.0, win.y / 2.0),
        zoom: v2(2.0 / win.x, 2.0 / win.y),
        ..Default::default()
    });
}

/// Square capture canvas (`--icon`): the window shows `units` logical px across, centered
/// on `center`, with text rasterized for that zoom. Clears to transparent.
pub fn begin_square(units: f32, center: Vec2) {
    set_default_camera();
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
    let win = screen_width().min(screen_height());
    let dpi = macroquad::miniquad::window::dpi_scale();
    PIXEL_SCALE.store((win / units * dpi).to_bits(), Ordering::Relaxed);
    set_camera(&Camera2D {
        target: center,
        zoom: v2(2.0 / units, 2.0 / units),
        ..Default::default()
    });
}

/// Deterministic shake offset of up to `amp` px; `t` is time in seconds.
pub fn shake_offset(amp: f32, t: f32) -> Vec2 {
    if amp <= 0.0 {
        return Vec2::ZERO;
    }
    let x = (t * 71.0).sin() * 0.6 + (t * 113.0 + 1.3).sin() * 0.4;
    let y = (t * 89.0 + 0.7).sin() * 0.6 + (t * 131.0 + 2.1).sin() * 0.4;
    v2(x * amp, y * amp)
}

/// Screen shake state (DESIGN §6.3): `trigger(px, secs)`, `update(dt)`, `offset()`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shake {
    amp: f32,
    dur: f32,
    left: f32,
    t: f32,
}

impl Shake {
    /// Start a shake; a weaker shake never cuts a stronger one short.
    pub fn trigger(&mut self, amp: f32, dur: f32) {
        if amp >= self.current_amp() {
            self.amp = amp;
            self.dur = dur.max(1e-3);
            self.left = dur;
        }
    }

    pub fn update(&mut self, dt: f32) {
        self.t += dt;
        self.left = (self.left - dt).max(0.0);
    }

    fn current_amp(&self) -> f32 {
        if self.left <= 0.0 {
            0.0
        } else {
            self.amp * self.left / self.dur
        }
    }

    pub fn offset(&self) -> Vec2 {
        shake_offset(self.current_amp(), self.t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glyph_raster_sizes_stay_few_for_animated_text() {
        assert_eq!(glyph_raster_px(17.0), 17.0);
        assert_eq!(glyph_raster_px(0.2), 1.0);
        // The 100+ combo pulses 86..106 logical px; at a phone's 2.25 px per logical px
        // that must reuse a handful of rasters, never one per frame.
        let mut sizes: Vec<u32> = (0..=200)
            .map(|i| glyph_raster_px((86.0 + i as f32 * 0.1) * 2.25) as u32)
            .collect();
        sizes.dedup();
        assert!(sizes.len() <= 4, "{sizes:?}");
        assert!(sizes.iter().all(|&s| s as f32 <= MAX_GLYPH_PX));
        // Never rasterized smaller than shown below the cap (downscaling stays crisp).
        for t in [33.0, 40.0, 77.7, 150.0] {
            assert!(glyph_raster_px(t) >= t, "{t}");
        }
    }

    #[test]
    fn letterbox_exact_ratio_fills_window() {
        let vp = letterbox_viewport(v2(480.0, 960.0));
        assert_eq!((vp.x, vp.y, vp.w, vp.h), (0.0, 0.0, 480.0, 960.0));
    }

    #[test]
    fn letterbox_wide_window_pillarboxes() {
        let vp = letterbox_viewport(v2(1600.0, 960.0));
        assert_eq!((vp.x, vp.y, vp.w, vp.h), (560.0, 0.0, 480.0, 960.0));
    }

    #[test]
    fn letterbox_tall_window_bars_top_bottom() {
        let vp = letterbox_viewport(v2(480.0, 1560.0));
        assert_eq!((vp.x, vp.y, vp.w, vp.h), (0.0, 300.0, 480.0, 960.0));
    }

    #[test]
    fn window_to_logical_maps_center_corner_and_bars() {
        let win = v2(1600.0, 960.0);
        assert_eq!(window_to_logical(v2(800.0, 480.0), win), v2(240.0, 480.0));
        assert_eq!(window_to_logical(v2(560.0, 0.0), win), v2(0.0, 0.0));
        assert!(!in_logical_bounds(window_to_logical(v2(10.0, 400.0), win)));
        let big = v2(960.0, 1920.0);
        assert_eq!(window_to_logical(v2(960.0, 1920.0), big), v2(480.0, 960.0));
    }

    #[test]
    fn shake_decays_to_zero() {
        let mut s = Shake::default();
        s.trigger(4.0, 0.14);
        s.update(0.05);
        let o = s.offset();
        assert!(o.x.abs() <= 4.0 && o.y.abs() <= 4.0);
        s.update(0.2);
        assert_eq!(s.offset(), Vec2::ZERO);
    }
}
