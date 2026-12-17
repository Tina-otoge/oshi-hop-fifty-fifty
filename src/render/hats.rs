//! Hats / accessories (DESIGN §3.5). Drawn as separate stickers in the character's local
//! space so they keep a full outline. `anchor` is the top of the head (`(0, -40)`-ish).

use std::f32::consts::{PI, TAU};

use macroquad::math::{Rect, Vec2};

use super::characters::{Ctx, oval};
use super::palette::{self as pal, rgb};
use super::shapes::{arc_pts, rounded_rect_pts, star_pts, v2};
use super::sketch::{Sketch, pts};

/// Front hand position, matching the arm nubs `body` draws.
fn hand(cx: &Ctx) -> Vec2 {
    if cx.rising {
        v2(cx.f * 11.0, -17.0)
    } else {
        v2(cx.f * 10.0, -10.5)
    }
}

/// Parts that go behind the character.
pub(crate) fn draw_back(sk: &mut Sketch, hat_id: &str, cx: &Ctx, _anchor: Vec2) {
    let b = cx.back();
    match hat_id {
        "copium_tank" => {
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
        "shark_tail" => {
            let navy = rgb(0x1E293B);
            let sway = (cx.t * 5.0).sin() * 1.5;
            sk.sil_ellipse(v2(b * 11.0, -8.0 + sway * 0.3), 7.0, 3.8, b * 18.0, navy);
            let fin = vec![
                v2(b * 10.0, -8.5),
                v2(b * 21.0, -17.0 + sway),
                v2(b * 17.0, -8.0),
                v2(b * 20.5, -1.0 + sway),
            ];
            sk.sil(fin, navy);
            sk.line(
                pts(&[(b * 8.0, -9.6), (b * 15.0, -10.2)]),
                1.6,
                pal::CRIMSON,
            );
        }
        "travel_box" => {
            sk.sil(
                rounded_rect_pts(Rect::new(b * 12.0 - 6.0, -21.0, 12.0, 15.0), 1.6),
                rgb(0x92400E),
            );
        }
        "bass_guitar" => {
            sk.sil_line(
                pts(&[(b * 8.0, -20.0), (b * 11.0, -36.0), (b * 12.0, -48.0)]),
                2.6,
                rgb(0x78350F),
            );
            sk.sil(
                pts(&[
                    (b * 9.5, -48.0),
                    (b * 14.5, -48.5),
                    (b * 17.0, -54.0),
                    (b * 12.0, -53.0),
                ]),
                rgb(0x1C1917),
            );
            sk.circle(v2(b * 11.5, -50.5), 0.9, pal::SILVER);
            sk.circle(v2(b * 14.0, -51.5), 0.9, pal::SILVER);
        }
        // Planted behind the shoulder like the original pose: a front-hand staff
        // would cut across the head on every oshi.
        "boom_staff" => {
            let x = b * 13.0;
            sk.sil_line(pts(&[(x, -4.0), (x, -45.0)]), 2.2, rgb(0x5B3A29));
            sk.sil_circle(v2(x, -49.5), 4.5, rgb(0xB91C1C));
        }
        _ => {}
    }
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
        "grinning_skull_mask" => {
            let c = v2(0.0, -27.0 + dy);
            let bone = rgb(0xF8FAFC);
            sk.sil(oval(c, 10.5, 9.5, 0.0), bone);
            let eyes_y = c.y - 2.0;
            for s in [-1.0f32, 1.0] {
                sk.detail(oval(v2(s * 4.2, eyes_y), 2.6, 3.0, 0.0), pal::INK);
            }
            let glow = 0.55 + 0.45 * (cx.t * 3.0).sin().abs();
            sk.detail(
                oval(v2(cx.f * 4.2, eyes_y), 1.3, 1.6, 0.0),
                pal::with_alpha(rgb(0x38BDF8), glow),
            );
            sk.detail(
                pts(&[(0.0, c.y + 1.4), (-1.0, c.y + 3.2), (1.0, c.y + 3.2)]),
                pal::INK,
            );
            sk.line(
                pts(&[
                    (-8.0, c.y + 5.2),
                    (-4.0, c.y + 6.6),
                    (4.0, c.y + 6.6),
                    (8.0, c.y + 5.2),
                ]),
                1.0,
                pal::INK,
            );
            for x in [-4.0f32, 0.0, 4.0] {
                sk.line(pts(&[(x, c.y + 5.6), (x, c.y + 7.4)]), 0.8, pal::INK);
            }
        }
        "green_striped_sweater" => {
            let green = rgb(0x4D9A3E);
            sk.sil(
                pts(&[
                    (-7.0, -18.5),
                    (7.0, -18.5),
                    (9.0, -15.0),
                    (10.0, -5.0),
                    (8.5, -2.5),
                    (-8.5, -2.5),
                    (-10.0, -5.0),
                    (-9.0, -15.0),
                ]),
                green,
            );
            sk.detail(
                pts(&[(-9.6, -11.0), (9.6, -11.0), (9.8, -7.8), (-9.8, -7.8)]),
                rgb(0xFACC15),
            );
            sk.line(
                pts(&[(-4.5, -18.5), (0.0, -16.0), (4.5, -18.5)]),
                1.2,
                rgb(0x2F6B27),
            );
        }
        "x_hair_clip" => {
            let c = v2(cx.f * 7.0, -35.0 + dy);
            let white = rgb(0xF8FAFC);
            sk.line(
                pts(&[(c.x - 1.5, c.y - 1.5), (c.x + 1.5, c.y + 1.5)]),
                1.2,
                white,
            );
            sk.line(
                pts(&[(c.x - 1.5, c.y + 1.5), (c.x + 1.5, c.y - 1.5)]),
                1.2,
                white,
            );
        }
        "victory_ribbon" => {
            let red = rgb(0xDC2626);
            let k = v2(cx.f * 10.2, -43.0 + dy);
            let s = cx.f;
            sk.sil(
                pts(&[
                    (k.x, k.y),
                    (k.x + s * 5.0, k.y - 3.5),
                    (k.x + s * 5.0, k.y + 2.5),
                ]),
                red,
            );
            sk.sil(
                pts(&[
                    (k.x, k.y),
                    (k.x - s * 2.5, k.y - 4.5),
                    (k.x - s * 3.5, k.y + 1.0),
                ]),
                red,
            );
            sk.line(pts(&[(k.x, k.y), (k.x + s * 2.0, k.y + 6.0)]), 1.5, red);
            sk.circle(k, 1.4, rgb(0x991B1B));
        }
        "lucky_gems" => {
            let crystal = rgb(0x9333EA);
            for (i, x) in [-8.5f32, 0.0, 8.5].into_iter().enumerate() {
                let bob = (cx.t * 3.0 + i as f32 * 2.1).sin() * 1.4;
                let y = -49.0 + bob + dy - if i == 1 { 2.5 } else { 0.0 };
                sk.sil(
                    pts(&[(x, y - 4.0), (x + 2.6, y), (x, y + 4.0), (x - 2.6, y)]),
                    crystal,
                );
                sk.detail(
                    pts(&[(x, y - 3.0), (x, y + 1.0), (x - 1.8, y)]),
                    rgb(0xC4B5FD),
                );
            }
        }
        "student_halo" => {
            let bob = (cx.t * 2.0).sin() * 0.8;
            let c = v2(0.0, -47.5 + bob + dy);
            sk.detail(oval(c, 13.5, 4.8, 0.0), pal::with_alpha(pal::CYAN, 0.22));
            sk.ring(oval(c, 11.0, 3.0, 0.0), 2.0, pal::CYAN);
            sk.ring(oval(c, 7.0, 1.7, 0.0), 1.2, pal::CYAN_LIGHT);
        }
        "stage_lamp" => {
            let joint = rgb(0x64748B);
            let lamp = cx.f * -2.0;
            let base = a.y + 0.5;
            let top = base - 4.0;
            sk.sil_line(pts(&[(0.0, base), (lamp, top)]), 1.4, joint);
            sk.sil(
                pts(&[
                    (lamp - 3.2, top),
                    (lamp + 3.2, top),
                    (lamp + 2.0, top - 4.5),
                    (lamp - 2.0, top - 4.5),
                ]),
                rgb(0x991B1B),
            );
            sk.detail(
                pts(&[
                    (lamp - 2.6, top - 0.8),
                    (lamp + 2.6, top - 0.8),
                    (lamp + 1.7, top - 3.6),
                    (lamp - 1.7, top - 3.6),
                ]),
                rgb(0xDC2626),
            );
        }
        "echo_butterflies" => {
            let gold_teal = rgb(0x2DD4BF);
            for (x, s) in [(-9.5f32, -1.0f32), (9.5, 1.0)] {
                let y = -37.0 + dy;
                let flap = 1.0 + (cx.t * 6.0 + x).sin() * 0.15;
                sk.sil_front(
                    oval(v2(x + s * 2.0, y - 1.5), 2.6 * flap, 1.8, s * -30.0),
                    pal::GOLD,
                );
                sk.sil_front(
                    oval(v2(x + s * 1.6, y + 1.6), 2.0 * flap, 1.5, s * 30.0),
                    gold_teal,
                );
                sk.circle(v2(x, y), 0.9, pal::INK);
            }
        }
        "pet_jellyfish" => {
            let bob = (cx.t * 2.2).sin() * 1.8;
            let j = v2(cx.back() * 16.0, -37.0 + bob + dy);
            sk.sil_circle(j, 4.0, rgb(0xEEF2FF));
            for k in 0..3 {
                let x = j.x + (k as f32 - 1.0) * 2.2;
                let wig = (cx.t * 3.0 + k as f32).sin() * 0.8;
                sk.line(
                    pts(&[(x, j.y + 3.2), (x + wig, j.y + 5.4), (x - wig, j.y + 7.4)]),
                    1.0,
                    rgb(0xA5B4FC),
                );
            }
        }
        "pocket_bat" => {
            let bat = v2(cx.back() * 16.0, -45.0 + dy + (cx.t * 4.0).sin() * 2.0);
            let flap = (cx.t * TAU / 0.4).sin() * 1.5;
            sk.sil_circle(bat, 2.6, rgb(0x6D1F4F));
            for s in [-1.0f32, 1.0] {
                sk.sil(
                    pts(&[
                        (bat.x + s * 1.4, bat.y - 0.6),
                        (bat.x + s * 5.2, bat.y - 2.2 + flap),
                        (bat.x + s * 2.2, bat.y + 1.4),
                    ]),
                    rgb(0xF43F5E),
                );
                sk.circle(v2(bat.x + s * 0.9, bat.y - 0.6), 0.5, pal::WHITE);
            }
        }
        "tower_shield" => {
            let h = hand(cx);
            let c = v2(h.x + cx.f * 3.0, h.y - 3.0);
            let body = [
                (c.x - 7.0, c.y - 9.0),
                (c.x + 7.0, c.y - 9.0),
                (c.x + 7.0, c.y + 2.0),
                (c.x, c.y + 10.0),
                (c.x - 7.0, c.y + 2.0),
            ];
            sk.sil(pts(&body), rgb(0x64748B));
            sk.line(
                pts(&[(c.x, c.y - 8.0), (c.x, c.y + 8.0)]),
                1.2,
                rgb(0xCBD5E1),
            );
            sk.line(
                pts(&[(c.x - 6.0, c.y - 2.0), (c.x + 6.0, c.y - 2.0)]),
                1.2,
                rgb(0xCBD5E1),
            );
            sk.sil_circle(c, 2.0, pal::GOLD);
        }
        "pastel_mic" => {
            let h = hand(cx);
            let dir = if cx.rising {
                v2(cx.f * 2.6, -6.5)
            } else {
                v2(cx.f * 3.0, -6.0)
            };
            let tip = h + dir;
            sk.sil_line(pts(&[(h.x, h.y), (tip.x, tip.y)]), 1.8, rgb(0x374151));
            sk.sil_circle(tip, 1.7, rgb(0xF472B6));
            sk.circle(tip + v2(cx.f * 0.9, -0.9), 0.6, rgb(0x374151));
        }
        "legend_trophy" => {
            let lift = if cx.rising { -4.0 } else { 0.0 };
            let b = hand(cx) + v2(cx.f * 1.5, -1.0 + lift);
            let rim = b.y - 11.0;
            let deep = rgb(0xCA8A04);
            for (side, a0) in [(-1.0f32, PI / 2.0), (1.0, -PI / 2.0)] {
                let handle = arc_pts(v2(b.x + side * 5.2, rim + 2.6), 2.4, 2.4, a0, a0 + PI, 8);
                sk.sil_line(handle, 1.2, pal::GOLD);
            }
            sk.sil_line(pts(&[(b.x, b.y), (b.x, rim + 5.0)]), 1.8, pal::GOLD);
            sk.sil(
                rounded_rect_pts(Rect::new(b.x - 4.0, b.y - 1.2, 8.0, 2.6), 1.0),
                deep,
            );
            sk.sil(arc_pts(v2(b.x, rim), 5.5, 6.5, 0.0, PI, 10), pal::GOLD);
            sk.detail(
                pts(&[
                    (b.x - 3.6, rim + 0.8),
                    (b.x - 2.2, rim + 0.8),
                    (b.x - 1.6, rim + 4.4),
                    (b.x - 2.6, rim + 4.0),
                ]),
                pal::GOLD_LIGHT,
            );
            sk.line(
                pts(&[(b.x - 5.0, rim + 0.4), (b.x + 5.0, rim + 0.4)]),
                0.9,
                deep,
            );
            let phase = (cx.t % 0.8) / 0.8;
            let s = (phase * PI).sin() * 3.0;
            if s > 0.3 {
                let at = v2(b.x + cx.f * 4.5, rim - 2.5);
                sk.detail(star_pts(at, s, s * 0.3, 4, 0.0), pal::WHITE);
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
