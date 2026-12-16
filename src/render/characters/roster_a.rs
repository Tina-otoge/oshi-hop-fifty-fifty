//! Starter and early-batch recipes: Mochi-tan, Racco, Pebbo, Sensei-Chan (DESIGN §3.3).

use macroquad::math::{Rect, Vec2};

use super::super::palette::{self as pal, rgb};
use super::super::shapes::{arc_pts, rounded_rect_pts, v2};
use super::super::sketch::{Sketch, mirror, pts};
use super::{Ctx, Eyes, bangs, body, face, hair_cap, head, oval, side_locks};

pub(crate) fn mochi_tan(sk: &mut Sketch, cx: &Ctx) {
    let white = pal::WHITE;
    let pink = rgb(0xF9A8D4);
    let inner = rgb(0xF472B6);
    let mint = rgb(0x6EE7B7);
    body(sk, cx, white, white, inner);
    let ear = [(13.5, -33.0), (11.5, -48.5), (3.5, -39.5)];
    sk.sil(pts(&ear), white);
    sk.sil(mirror(&ear), white);
    sk.sil_circle(v2(0.0, -28.5), 14.2, white);
    let inner_ear = [(11.4, -37.0), (10.9, -45.0), (6.6, -40.0)];
    sk.detail(pts(&inner_ear), inner);
    sk.detail(mirror(&inner_ear), inner);
    sk.inked(oval(v2(0.0, -26.5), 11.0, 10.6, 0.0), pal::SKIN, 1.2);
    face(sk, cx, Eyes::Normal);
    let cap = arc_pts(
        v2(0.0, -27.0),
        11.0,
        10.6,
        200f32.to_radians(),
        340f32.to_radians(),
        14,
    );
    sk.detail(cap, pink);
    bangs(sk, pink, -10.4, 10.4, -31.0, 5, 1.4);
    sk.ellipse(v2(-10.9, -25.5), 1.8, 4.0, 8.0, pink);
    sk.ellipse(v2(10.9, -25.5), 1.8, 4.0, -8.0, pink);
    sk.sil(
        pts(&[(2.0, -16.5), (6.5, -16.5), (8.0, -9.5), (4.0, -9.0)]),
        mint,
    );
    sk.sil(
        rounded_rect_pts(Rect::new(-10.0, -19.5, 20.0, 4.6), 2.2),
        mint,
    );
    let mic = rgb(0x374151);
    sk.line(pts(&[(-4.2, -11.5), (-2.6, -15.0)]), 0.9, mic);
    sk.circle(v2(-4.5, -10.6), 1.8, mic);
}

/// Points of a tail stripe across an ellipse of half-length `len`, half-width `wid`.
fn across(c: Vec2, dir: Vec2, d: f32, len: f32, wid: f32) -> Vec<Vec2> {
    let hw = wid * (1.0 - (d / len).powi(2)).max(0.0).sqrt() * 0.92;
    let n = v2(-dir.y, dir.x);
    let p = c + dir * d;
    vec![p - n * hw, p + n * hw]
}

pub(crate) fn racco(sk: &mut Sketch, cx: &Ctx) {
    let coat = rgb(0x334155);
    let hair = rgb(0xCBD5E1);
    let grey = rgb(0x94A3B8);
    let dark = rgb(0x1E293B);
    let b = cx.back();
    let rot = if b > 0.0 { -50.0 } else { -130.0 } + (cx.t * 4.0).sin() * 6.0;
    let c = v2(b * 13.5, -11.0);
    let dir = Vec2::from_angle(f32::to_radians(rot));
    sk.sil_ellipse(c, 9.5, 5.0, rot, grey);
    for d in [-2.5, 2.2] {
        sk.line(across(c, dir, d, 9.5, 5.0), 2.2, dark);
    }
    sk.line(across(c, dir, 6.8, 9.5, 5.0), 3.4, dark);
    body(sk, cx, coat, coat, dark);
    sk.line(pts(&[(0.0, -18.0), (0.0, -3.5)]), 1.4, pal::GOLD);
    sk.line(pts(&[(-9.6, -5.0), (9.6, -5.0)]), 1.2, pal::GOLD);
    for tuft in [
        [
            (-12.5, -34.0),
            (-15.5, -40.0),
            (-12.0, -44.0),
            (-6.0, -38.5),
        ],
        [(-7.5, -38.5), (-6.0, -45.5), (-2.5, -44.5), (0.0, -40.5)],
        [(-0.5, -40.5), (2.5, -45.5), (6.0, -44.0), (7.5, -38.5)],
        [(6.5, -38.5), (11.5, -42.5), (13.5, -39.5), (12.5, -33.0)],
    ] {
        sk.sil(pts(&tuft), hair);
    }
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.5, 11.5, -32.5, 4, 2.4);
    sk.line(pts(&[(-3.0, -38.5), (-5.0, -44.5)]), 1.8, pal::GOLD);
    sk.detail(pts(&[(2.5, -33.0), (5.5, -33.0), (3.8, -30.2)]), pal::GOLD);
}

pub(crate) fn pebbo(sk: &mut Sketch, extra: &mut Sketch, cx: &Ctx) {
    let lav = rgb(0xDDD6FE);
    let cape = rgb(0x4C1D95);
    let dress = rgb(0xA78BFA);
    let crystal = rgb(0x9333EA);
    body(sk, cx, dress, cape, cape);
    sk.sil(
        pts(&[
            (-8.0, -19.0),
            (8.0, -19.0),
            (12.5, -11.0),
            (10.0, -8.5),
            (-10.0, -8.5),
            (-12.5, -11.0),
        ]),
        cape,
    );
    sk.circle(v2(0.0, -16.5), 1.4, pal::GOLD);
    sk.sil_circle(v2(-11.5, -37.0), 5.2, lav);
    sk.sil_circle(v2(11.5, -37.0), 5.2, lav);
    head(sk, 12.0);
    let eyes = if cx.rising { Eyes::Smug } else { Eyes::Normal };
    face(sk, cx, eyes);
    hair_cap(sk, lav, 13.0);
    bangs(sk, lav, -11.0, 11.0, -32.5, 3, 3.5);
    side_locks(sk, lav, 6.0);
    for (i, x) in [-8.5f32, 0.0, 8.5].into_iter().enumerate() {
        let bob = (cx.t * 3.0 + i as f32 * 2.1).sin() * 1.4;
        let y = -49.0 + bob - if i == 1 { 2.5 } else { 0.0 };
        extra.sil(
            pts(&[(x, y - 4.0), (x + 2.6, y), (x, y + 4.0), (x - 2.6, y)]),
            crystal,
        );
        extra.detail(
            pts(&[(x, y - 3.0), (x, y + 1.0), (x - 1.8, y)]),
            rgb(0xC4B5FD),
        );
    }
}

pub(crate) fn sensei_chan(sk: &mut Sketch, extra: &mut Sketch, cx: &Ctx) {
    let blue = rgb(0x7DD3FC);
    let navy = rgb(0x1E3A8A);
    sk.sil(
        rounded_rect_pts(Rect::new(-13.5, -38.0, 27.0, 17.5), 6.0),
        blue,
    );
    body(sk, cx, pal::WHITE, pal::WHITE, rgb(0x1E293B));
    sk.sil(
        pts(&[(-9.4, -10.0), (9.4, -10.0), (11.5, -3.0), (-11.5, -3.0)]),
        navy,
    );
    sk.detail(
        pts(&[
            (-7.0, -18.5),
            (7.0, -18.5),
            (4.0, -13.0),
            (0.0, -11.5),
            (-4.0, -13.0),
        ]),
        navy,
    );
    sk.detail(pts(&[(-3.0, -18.5), (3.0, -18.5), (0.0, -14.5)]), pal::SKIN);
    sk.detail(pts(&[(-2.3, -14.5), (2.3, -14.5), (0.0, -9.8)]), pal::RED);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, blue, 13.0);
    sk.detail(
        pts(&[(-11.0, -33.0), (11.0, -33.0), (10.4, -30.6), (-10.4, -30.6)]),
        blue,
    );
    let lock = [(-13.2, -32.0), (-9.4, -32.0), (-9.4, -21.5), (-13.2, -21.5)];
    sk.sil(pts(&lock), blue);
    sk.sil(mirror(&lock), blue);
    let bob = (cx.t * 2.0).sin() * 0.8;
    let c = v2(0.0, -47.5 + bob);
    extra.detail(oval(c, 13.5, 4.8, 0.0), pal::with_alpha(pal::CYAN, 0.22));
    extra.ring(oval(c, 11.0, 3.0, 0.0), 2.0, pal::CYAN);
    extra.ring(oval(c, 7.0, 1.7, 0.0), 1.2, pal::CYAN_LIGHT);
}
