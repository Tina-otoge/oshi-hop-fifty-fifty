//! Procedural Vket/VTuber-style game logo (owner request 2026-12-15): sticker wordmark
//! "OSHI HOP" with a tilted gold "50/50" plate, a drawn LIVE chip and sparkles. All
//! shapes, no borrowed art, no font glyphs as icons. Drawn via per-letter
//! `draw_text_rot` calls so letters can tilt/bob individually; `copy::TITLE` stays the
//! accessible text copy.

use macroquad::camera::{set_camera, set_default_camera};
use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};
use macroquad::text::Font;
use macroquad::texture::{Image, get_screen_data};
use macroquad::window::{clear_background, next_frame};

use super::icons;
use super::palette::{self as pal, with_alpha};
use super::platforms::{PLATFORM_H, PlatformLook, draw_platform_tilted};
use super::shapes::{Mesh, rounded_rect_pts, v2};
use super::{
    Align, Fonts, LOGICAL_H, LOGICAL_W, begin_logical, draw_text, draw_text_rot, logical_camera,
    text_width,
};

/// Per-letter playful rotation (deg) for "OSHI HOP".
const TILTS: [f32; 8] = [-5.0, 3.0, -2.5, 4.0, 6.0, -4.0, 2.5, -3.0];
/// Per-letter vertical bob (px) for "OSHI HOP".
const BOWS: [f32; 8] = [0.0, -3.0, -1.5, -4.0, -2.0, -4.5, -1.0, -3.5];

const PLATE_TILT_DEG: f32 = -6.0;
const PLATE_TEXT: &str = "50/50";

fn rotate_about(pts: Vec<Vec2>, pivot: Vec2, deg: f32) -> Vec<Vec2> {
    let (sin, cos) = deg.to_radians().sin_cos();
    pts.into_iter()
        .map(|p| {
            let d = p - pivot;
            v2(
                pivot.x + d.x * cos - d.y * sin,
                pivot.y + d.x * sin + d.y * cos,
            )
        })
        .collect()
}

/// Draw the logo centered at `c` (cap-top line of the wordmark) at `scale` (1.0 = title size
/// 46 px letters, ~452 px wide total). `t` is time in seconds for the idle wobble.
/// Returns the wordmark's bounding rect (cap top to baseline of the letters).
pub fn draw_logo(font: &Font, c: Vec2, scale: f32, t: f32) -> Rect {
    let s = 46.0 * scale;
    let word = "OSHI HOP";
    let gap = s * 0.10;
    // Pre-measure each letter so tilts pivot around their own centers.
    let mut widths = [0.0f32; 8];
    let mut total = 0.0;
    for (i, ch) in word.chars().enumerate() {
        let mut w = text_width(font, &ch.to_string(), s);
        if ch == ' ' {
            w = s * 0.42;
        }
        widths[i] = w;
        total += w + gap;
    }
    total -= gap;
    let mut x = c.x - total / 2.0;
    let top = c.y;
    // Span of the first word ("OSHI") for the glass underline.
    let oshi_w = widths[..4].iter().sum::<f32>() + gap * 3.0;
    let mut drawn = Rect::new(x, top, total, s * 0.73);
    for (i, ch) in word.chars().enumerate() {
        if ch != ' ' {
            let w = widths[i];
            let tilt = TILTS[i] + (t * 1.7 + i as f32 * 1.3).sin() * 1.6;
            let bow = BOWS[i] * scale + (t * 2.3 + i as f32 * 0.9).sin() * 1.2 * scale;
            let cx = x + w / 2.0;
            // Sticker underlay: thick white outline stamped first, then ink rim, then fill.
            let fill = if i < 4 { pal::MINT } else { pal::MONEY };
            draw_text_rot(
                font,
                &ch.to_string(),
                s,
                v2(cx, top + bow),
                pal::WHITE,
                tilt,
                Some((pal::WHITE, 4.6 * scale)),
            );
            draw_text_rot(
                font,
                &ch.to_string(),
                s,
                v2(cx, top + bow),
                fill,
                tilt,
                Some((pal::INK, 2.0 * scale)),
            );
            drawn = Rect::new(
                drawn.x.min(x),
                drawn.y.min(top + bow),
                drawn.w.max(x + w - drawn.x),
                drawn.h.max(top + bow + s * 0.73 - drawn.y),
            );
        }
        x += widths[i] + gap;
    }
    // Intact Copium Glass pad underlining "OSHI": slightly tilted at rest; while the
    // logo wobbles it hovers and swings the tilt to both sides.
    let hover = (t * 1.9).sin() * s * 0.045;
    let tilt = -3.5 + (t * 1.3 + 1.0).sin() * 4.0;
    draw_platform_tilted(
        PlatformLook::CopiumGlass { shatter: 0.0 },
        "idol_stage_pastel",
        v2(
            c.x - total / 2.0 + oshi_w / 2.0,
            top + s * 0.73 + s * 0.16 + PLATFORM_H / 2.0 + hover,
        ),
        oshi_w - s * 0.06,
        t,
        tilt,
    );
    // "50/50" gold plate, slightly rotated, pinned to the wordmark's bottom-right corner.
    let ps = s * 0.52;
    let size = plate_size(font, ps);
    let (plate_w, plate_h) = (size.x, size.y);
    let plate = Rect::new(
        c.x + total / 2.0 - plate_w * 0.72,
        top + s * 0.68,
        plate_w,
        plate_h,
    );
    draw_plate(font, plate, ps, scale, 1.0);

    draw_live_chip(
        font,
        v2(c.x + total / 2.0 + s * 0.08, top - s * 0.62),
        s * 0.46,
        t,
        1.0,
    );
    icons::sparkle(
        v2(c.x + total / 2.0 + s * 0.88, top - s * 0.40),
        s * 0.30,
        pal::GOLD,
        t,
    );
    icons::sparkle(
        v2(c.x - total / 2.0 - s * 0.42, top + s * 0.22),
        s * 0.24,
        pal::MONEY,
        t + 1.7,
    );
    drawn
}

/// `--logo <png>` capture: render the wordmark alone on a transparent background, crop
/// the frame to the logo's opaque bounding box (no padding) and export `png`.
pub async fn run_shot(png: String) {
    let fonts = match Fonts::load() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("font load failed: {e}");
            return;
        }
    };
    for frame in 0..3 {
        begin_logical(v2(0.0, 0.0));
        // begin_logical clears opaque; re-clear through the default camera so the
        // exported PNG keeps its alpha channel.
        set_default_camera();
        clear_background(Color::new(0.0, 0.0, 0.0, 0.0));
        set_camera(&logical_camera(v2(0.0, 0.0)));
        draw_logo(
            &fonts.bold,
            v2(LOGICAL_W / 2.0, LOGICAL_H * 0.40),
            1.0,
            1.25,
        );
        if frame == 2 {
            let img = get_screen_data();
            let (w, h) = (img.width as usize, img.height as usize);
            // Tight bounding box of non-transparent pixels: the logo and nothing else.
            let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0usize, 0usize);
            for y in 0..h {
                for x in 0..w {
                    if img.bytes[(y * w + x) * 4 + 3] > 0 {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
            let (cw, ch) = if max_x >= min_x && max_y >= min_y {
                (max_x - min_x + 1, max_y - min_y + 1)
            } else {
                (1, 1)
            };
            let mut cropped = Vec::with_capacity(cw * ch * 4);
            for y in min_y..min_y + ch {
                let row = (y * w + min_x) * 4;
                cropped.extend_from_slice(&img.bytes[row..row + cw * 4]);
            }
            Image {
                width: cw as u16,
                height: ch as u16,
                bytes: cropped,
            }
            .export_png(&png);
            println!("saved {png} ({cw}x{ch})");
        }
        next_frame().await;
    }
}

/// The gold "50/50" plate in `pr`, rotated [`PLATE_TILT_DEG`] around its center, text
/// `ps` tall; `scale` sizes the outline and corners, `shadow` the drop shadow offset.
pub fn draw_plate(font: &Font, pr: Rect, ps: f32, scale: f32, shadow: f32) {
    let pivot = v2(pr.x + pr.w / 2.0, pr.y + pr.h / 2.0);
    let tilt = |pts: Vec<Vec2>| rotate_about(pts, pivot, PLATE_TILT_DEG);
    let mut m = Mesh::new();
    m.poly(
        &tilt(rounded_rect_pts(
            Rect::new(pr.x + 2.5 * shadow, pr.y + 3.5 * shadow, pr.w, pr.h),
            8.0 * scale,
        )),
        pal::CARD_SHADOW,
    );
    let body = tilt(rounded_rect_pts(pr, 8.0 * scale));
    m.poly(&body, pal::GOLD);
    m.stroke(&body, 2.2 * scale, pal::INK, true);
    m.poly(
        &tilt(rounded_rect_pts(
            Rect::new(
                pr.x + 3.0 * scale,
                pr.y + 3.0 * scale,
                pr.w - 6.0 * scale,
                pr.h * 0.32,
            ),
            5.0 * scale,
        )),
        with_alpha(pal::GOLD_LIGHT, 0.85),
    );
    m.draw();
    draw_text_rot(
        font,
        PLATE_TEXT,
        ps,
        v2(pivot.x, pivot.y - ps * 0.73 / 2.0),
        pal::INK,
        PLATE_TILT_DEG,
        None,
    );
}

/// Width and height of the plate for text `ps` tall.
pub fn plate_size(font: &Font, ps: f32) -> Vec2 {
    v2(text_width(font, PLATE_TEXT, ps) + ps * 0.9, ps * 1.05)
}

/// Streamer LIVE chip: white pill, ink border, pulsing red live dot + "LIVE" word.
/// `c` is the top-center; the pill is `s * 2.6` wide and `s * 0.92` tall. `line` scales
/// the outline and drop shadow.
pub fn draw_live_chip(font: &Font, c: Vec2, s: f32, t: f32, line: f32) {
    let w = s * 2.6;
    let h = s * 0.92;
    let r = Rect::new(c.x - w / 2.0, c.y, w, h);
    let mut m = Mesh::new();
    m.poly(
        &rounded_rect_pts(
            Rect::new(r.x + 2.0 * line, r.y + 2.5 * line, r.w, r.h),
            h / 2.0,
        ),
        pal::CARD_SHADOW,
    );
    m.poly(&rounded_rect_pts(r, h / 2.0), pal::CARD);
    m.stroke(&rounded_rect_pts(r, h / 2.0), 1.8 * line, pal::INK, true);
    m.draw();
    let txt = "LIVE";
    let ts = s * 0.52;
    let tw = text_width(font, txt, ts);
    let dot_r = s * 0.30;
    let gap = s * 0.22;
    // Center the dot + word group inside the pill.
    let gx = r.x + (r.w - (dot_r * 2.0 + gap + tw)) / 2.0;
    icons::live_dot(v2(gx + dot_r, r.y + h / 2.0), dot_r, pal::DANGER, t);
    draw_text(
        font,
        txt,
        ts,
        v2(gx + dot_r * 2.0 + gap, r.y + h / 2.0 - ts * 0.73 / 2.0),
        pal::INK,
        Align::Left,
        None,
    );
}
