//! Procedural Vket/VTuber-style game logo (owner request 2026-12-15): sticker wordmark
//! "OSHI HOP" with a tilted gold "50/50" plate, a bunny-ear chibi + halo mascot peeking
//! from behind the first letter, a drawn LIVE chip and sparkles. All shapes, no borrowed
//! art, no font glyphs as icons. Drawn via per-letter `draw_text_rot` calls so letters can
//! tilt/bob individually; `copy::TITLE` stays the accessible text copy.

use std::f32::consts::PI;

use macroquad::math::{Rect, Vec2};
use macroquad::text::Font;

use super::icons;
use super::palette::{self as pal, with_alpha};
use super::shapes::{Mesh, arc_pts, ellipse_pts, rounded_rect_pts, v2};
use super::{Align, draw_text, draw_text_rot, text_width};

/// Per-letter playful rotation (deg) for "OSHI HOP".
const TILTS: [f32; 8] = [-5.0, 3.0, -2.5, 4.0, 6.0, -4.0, 2.5, -3.0];
/// Per-letter vertical bob (px) for "OSHI HOP".
const BOWS: [f32; 8] = [0.0, -3.0, -1.5, -4.0, -2.0, -4.5, -1.0, -3.5];

const PLATE_TILT_DEG: f32 = -6.0;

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
    // "50/50" gold plate, slightly rotated, pinned to the wordmark's bottom-right corner.
    let ps = s * 0.52;
    let plate_txt = "50/50";
    let pw = text_width(font, plate_txt, ps);
    let plate_w = pw + ps * 0.9;
    let plate_h = ps * 1.05;
    let plate = Rect::new(
        c.x + total / 2.0 - plate_w * 0.72,
        top + s * 0.68,
        plate_w,
        plate_h,
    );
    let pr = plate;
    let pivot = v2(pr.x + pr.w / 2.0, pr.y + pr.h / 2.0);
    let tilt = |pts: Vec<Vec2>| rotate_about(pts, pivot, PLATE_TILT_DEG);
    let mut m = Mesh::new();
    m.poly(
        &tilt(rounded_rect_pts(
            Rect::new(pr.x + 2.5, pr.y + 3.5, pr.w, pr.h),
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
        plate_txt,
        ps,
        v2(pivot.x, pivot.y - ps * 0.73 / 2.0),
        pal::INK,
        PLATE_TILT_DEG,
        None,
    );

    draw_mascot(
        v2(c.x - total / 2.0 - s * 0.02, top - s * 0.34),
        s * 0.62,
        t,
    );
    draw_live_chip(
        font,
        v2(c.x + total / 2.0 + s * 0.08, top - s * 0.62),
        s * 0.46,
        t,
    );
    icons::sparkle(
        v2(c.x + total / 2.0 + s * 0.88, top - s * 0.40),
        s * 0.30,
        pal::RARITY_S,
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

/// Bunny-ear chibi head with a halo, peeking from behind the wordmark's left edge.
/// Local origin at the head center; drawn directly (not through Sketch, to layer behind).
fn draw_mascot(c: Vec2, s: f32, t: f32) {
    let bob = (t * 2.0).sin() * 1.5;
    let c = v2(c.x, c.y + bob);
    let mut m = Mesh::new();
    // Halo (behind everything): gold ring, tilted like a sticker.
    let hy = c.y - s * 0.78;
    let halo = ellipse_pts(v2(c.x, hy), s * 0.42, s * 0.13, -8.0, 28);
    m.poly(&halo, pal::RARITY_S);
    m.stroke(&halo, 1.6, pal::INK, true);
    // Bunny ears: two tall rounded ears with pink inner, flopped outward.
    for side in [-1.0f32, 1.0] {
        let ex = c.x + side * s * 0.30;
        let ey = c.y - s * 0.52;
        let tip = v2(ex + side * s * 0.16, ey - s * 0.62);
        let base_l = v2(ex - side * s * 0.16, ey + s * 0.10);
        let base_r = v2(ex + side * s * 0.16, ey + s * 0.10);
        let ear = vec![
            base_l,
            v2(ex - side * s * 0.10, ey - s * 0.42),
            tip,
            v2(ex + side * s * 0.10, ey - s * 0.42),
            base_r,
        ];
        m.fan(&ear, pal::WHITE);
        m.stroke(&ear, 2.0, pal::INK, true);
        let inner = vec![
            v2(ex - side * s * 0.05, ey - s * 0.06),
            v2(ex - side * s * 0.03, ey - s * 0.34),
            v2(ex + side * s * 0.05, ey - s * 0.46),
            v2(ex + side * s * 0.06, ey - s * 0.08),
        ];
        m.fan(&inner, pal::BLUSH);
    }
    // Head: round skin blob with ink outline.
    let head = ellipse_pts(c, s * 0.46, s * 0.42, 0.0, 24);
    m.fan(&head, pal::SKIN);
    m.stroke(&head, 2.2, pal::INK, true);
    // Eyes: big oval eyes with specular dot.
    for side in [-1.0f32, 1.0] {
        let e = v2(c.x + side * s * 0.17, c.y - s * 0.02);
        m.ellipse(e, s * 0.085, s * 0.12, pal::EYE);
        m.disc(v2(e.x + s * 0.03, e.y - s * 0.045), s * 0.028, pal::WHITE);
    }
    // Blush + mouth.
    m.ellipse(
        v2(c.x - s * 0.28, c.y + s * 0.12),
        s * 0.07,
        s * 0.045,
        pal::BLUSH,
    );
    m.ellipse(
        v2(c.x + s * 0.28, c.y + s * 0.12),
        s * 0.07,
        s * 0.045,
        pal::BLUSH,
    );
    let mouth = arc_pts(
        v2(c.x, c.y + s * 0.10),
        s * 0.07,
        s * 0.06,
        0.15 * PI,
        0.85 * PI,
        8,
    );
    m.stroke(&mouth, 1.6, pal::INK, false);
    m.draw();
}

/// Streamer LIVE chip: white pill, ink border, pulsing red live dot + "LIVE" word.
fn draw_live_chip(font: &Font, c: Vec2, s: f32, t: f32) {
    let w = s * 2.6;
    let h = s * 0.92;
    let r = Rect::new(c.x - w / 2.0, c.y, w, h);
    let mut m = Mesh::new();
    m.poly(
        &rounded_rect_pts(Rect::new(r.x + 2.0, r.y + 2.5, r.w, r.h), h / 2.0),
        pal::CARD_SHADOW,
    );
    m.poly(&rounded_rect_pts(r, h / 2.0), pal::CARD);
    m.stroke(&rounded_rect_pts(r, h / 2.0), 1.8, pal::INK, true);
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
