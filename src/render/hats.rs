//! Hats / accessories (DESIGN §3.5). Drawn as separate stickers in the character's local
//! space so they keep a full outline. `anchor` is the top of the head (`(0, -40)`-ish).

use std::f32::consts::PI;

use macroquad::math::{Rect, Vec2};

use super::characters::{Ctx, oval};
use super::palette::{self as pal, rgb};
use super::shapes::{arc_pts, rounded_rect_pts, star_pts, v2};
use super::sketch::{Sketch, pts};

/// Parts that go behind the character (Copium Tank canister).
pub(crate) fn draw_back(sk: &mut Sketch, hat_id: &str, cx: &Ctx, _anchor: Vec2) {
    if hat_id != "copium_tank" {
        return;
    }
    let b = cx.back();
    let x = b * 12.0;
    let green = rgb(0x10B981);
    sk.sil(
        rounded_rect_pts(Rect::new(x - 4.5, -24.0, 9.0, 16.0), 3.5),
        green,
    );
    sk.sil(
        rounded_rect_pts(Rect::new(x - 2.0, -27.0, 4.0, 3.5), 1.0),
        rgb(0x94A3B8),
    );
    sk.detail(
        rounded_rect_pts(Rect::new(x - 4.5, -17.5, 9.0, 3.0), 0.5),
        pal::WHITE,
    );
    sk.line(
        pts(&[(x - 2.6, -21.5), (x - 2.6, -19.5)]),
        1.0,
        rgb(0x6EE7B7),
    );
    let phase = (cx.t % 1.2) / 1.2;
    let puff = pal::with_alpha(rgb(0xBBF7D0), 1.0 - phase);
    sk.circle(
        v2(x + b * phase * 3.0, -28.0 - phase * 9.0),
        1.2 + phase * 1.8,
        puff,
    );
}

/// Parts that go in front of the character.
pub(crate) fn draw_front(sk: &mut Sketch, hat_id: &str, cx: &Ctx, a: Vec2) {
    let dy = a.y + 40.5;
    match hat_id {
        "cardboard_crown" => {
            let y = a.y;
            let crown = [
                (-10.0, y + 3.0),
                (-10.0, y - 6.5),
                (-5.0, y - 1.5),
                (0.0, y - 8.0),
                (5.0, y - 1.5),
                (10.0, y - 6.5),
                (10.0, y + 3.0),
            ];
            sk.sil(pts(&crown), rgb(0xD97706));
            sk.detail(
                pts(&[
                    (-7.5, y - 0.5),
                    (-2.5, y + 0.8),
                    (-3.0, y + 2.4),
                    (-8.0, y + 1.1),
                ]),
                rgb(0xFEF3C7),
            );
            sk.line(pts(&[(1.5, y + 1.5), (8.0, y + 1.5)]), 0.8, rgb(0xB45309));
        }
        "stream_headphones" => {
            let band = arc_pts(
                v2(0.0, -28.0 + dy),
                14.5,
                14.5,
                195f32.to_radians(),
                345f32.to_radians(),
                16,
            );
            sk.sil_line(band, 2.6, rgb(0xEC4899));
            for s in [-1.0f32, 1.0] {
                let r = Rect::new(s * 14.0 - 3.0, -32.0 + dy, 6.0, 10.0);
                sk.sil(rounded_rect_pts(r, 2.6), pal::CYAN);
                sk.line(
                    pts(&[(s * 14.0, -29.5 + dy), (s * 14.0, -24.5 + dy)]),
                    1.2,
                    pal::CYAN_LIGHT,
                );
            }
        }
        "copium_tank" => {
            let b = cx.back();
            sk.line(
                pts(&[(b * 8.5, -18.0), (-b * 7.5, -7.0)]),
                1.8,
                rgb(0x065F46),
            );
        }
        "red_superchat_badge" => {
            let ang = cx.t * 2.2;
            let c = v2(19.0 + ang.cos() * 2.0, -35.0 + dy + ang.sin() * 3.0);
            sk.sil(
                rounded_rect_pts(Rect::new(c.x - 11.0, c.y - 6.0, 22.0, 12.0), 6.0),
                pal::CRIMSON,
            );
            tiny_label(sk, c, 6.0);
        }
        "trashcan_lid_hat" => {
            let y = a.y + 1.0;
            sk.sil(oval(v2(0.0, y), 12.0, 3.2, -12.0), rgb(0x94A3B8));
            sk.ring(oval(v2(0.0, y), 7.5, 1.6, -12.0), 0.9, rgb(0xCBD5E1));
            let handle = arc_pts(v2(-0.6, y - 2.0), 3.6, 3.0, PI, 2.0 * PI, 8);
            sk.sil_line(handle, 1.6, rgb(0x475569));
        }
        "golden_whale_crown" => {
            let y = a.y;
            let crown = [
                (-11.0, y + 3.0),
                (-11.0, y - 6.0),
                (-5.5, y - 2.0),
                (0.0, y - 9.0),
                (5.5, y - 2.0),
                (11.0, y - 6.0),
                (11.0, y + 3.0),
            ];
            sk.sil(pts(&crown), pal::GOLD);
            for (x, ty) in [(-11.0, y - 6.0), (0.0, y - 9.0), (11.0, y - 6.0)] {
                sk.sil_circle(v2(x, ty), 1.6, pal::GOLD_LIGHT);
            }
            sk.line(
                pts(&[(-10.5, y + 1.0), (10.5, y + 1.0)]),
                1.0,
                rgb(0xCA8A04),
            );
            sk.detail(
                pts(&[
                    (0.0, y - 3.5),
                    (2.2, y - 0.5),
                    (0.0, y + 2.5),
                    (-2.2, y - 0.5),
                ]),
                pal::RED,
            );
            let phase = (cx.t % 0.6) / 0.6;
            let s = (phase * PI).sin() * 3.2;
            if s > 0.3 {
                sk.detail(star_pts(v2(8.0, y - 8.5), s, s * 0.3, 4, 0.0), pal::WHITE);
            }
        }
        _ => {}
    }
}

/// White "$50" in tiny stroke glyphs centred on `c`, glyph height `h`.
fn tiny_label(sk: &mut Sketch, c: Vec2, h: f32) {
    let w = h * 0.55;
    let gap = h * 0.25;
    let x0 = c.x - (3.0 * w + 2.0 * gap) / 2.0;
    let top = c.y - h / 2.0;
    let lw = 1.1;
    let at = |gx: f32, fx: f32, fy: f32| v2(gx + fx * w, top + fy * h);
    let g = x0;
    sk.line(
        vec![
            at(g, 1.0, 0.18),
            at(g, 0.0, 0.18),
            at(g, 0.0, 0.5),
            at(g, 1.0, 0.5),
            at(g, 1.0, 0.82),
            at(g, 0.0, 0.82),
        ],
        lw,
        pal::WHITE,
    );
    sk.line(
        vec![at(g, 0.5, -0.05), at(g, 0.5, 1.05)],
        lw * 0.8,
        pal::WHITE,
    );
    let g = x0 + w + gap;
    sk.line(
        vec![
            at(g, 1.0, 0.0),
            at(g, 0.0, 0.0),
            at(g, 0.0, 0.45),
            at(g, 1.0, 0.45),
            at(g, 1.0, 1.0),
            at(g, 0.0, 1.0),
        ],
        lw,
        pal::WHITE,
    );
    let g = x0 + 2.0 * (w + gap);
    sk.ring(
        oval(v2(g + w / 2.0, c.y), w / 2.0, h / 2.0, 0.0),
        lw,
        pal::WHITE,
    );
}
