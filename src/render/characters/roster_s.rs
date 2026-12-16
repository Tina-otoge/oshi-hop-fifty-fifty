//! Early-batch recipes: Twin-Wan, Gnomie-Roo, Gold-Sprint, Shore-Echo (DESIGN §3.3).

use std::f32::consts::PI;

use macroquad::math::Vec2;

use super::super::palette::{self as pal, rgb};
use super::super::shapes::{arc_pts, v2};
use super::super::sketch::{Sketch, mirror, pts};
use super::{Ctx, Eyes, SHOE, bangs, body, face, hair_cap, head, oval, side_locks};

pub(crate) fn twin_wan(sk: &mut Sketch, cx: &Ctx) {
    let pink = rgb(0xF472B6);
    let blue = rgb(0x60A5FA);
    let b = cx.back();
    let wag = (cx.t * 14.0).sin() * 14.0;
    let rot = if b > 0.0 { -55.0 } else { -125.0 } + wag;
    let c = v2(b * 12.5, -11.0);
    let dir = Vec2::from_angle(f32::to_radians(rot));
    sk.sil_ellipse(c, 8.0, 5.0, rot, rgb(0xFBCFE8));
    sk.ellipse(c + dir * 5.0, 3.2, 3.4, rot, blue);
    body(sk, cx, pal::WHITE, pal::WHITE, SHOE);
    sk.line(
        pts(&[(-6.5, -17.5), (0.0, -15.0), (6.5, -17.5)]),
        1.6,
        pal::GOLD,
    );
    sk.sil_circle(v2(0.0, -14.0), 2.4, pal::GOLD);
    sk.line(pts(&[(0.0, -13.6), (0.0, -12.2)]), 0.8, pal::INK);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    let c = v2(0.0, -28.0);
    let mut left = arc_pts(c, 13.0, 13.0, 198f32.to_radians(), 1.5 * PI, 8);
    left.push(v2(0.0, -32.0));
    let mut right = arc_pts(c, 13.0, 13.0, 1.5 * PI, 342f32.to_radians(), 8);
    right.push(v2(0.0, -32.0));
    sk.sil(left, pink);
    sk.sil(right, blue);
    bangs(sk, pink, -11.0, 0.0, -32.5, 2, 3.5);
    bangs(sk, blue, 0.0, 11.0, -32.5, 2, 3.5);
    let flop = (cx.t * 5.0).sin() * 4.0;
    sk.sil_front(oval(v2(-13.0, -29.5), 3.8, 8.0, 22.0 + flop), pink);
    sk.sil_front(oval(v2(13.0, -29.5), 3.8, 8.0, -22.0 - flop), blue);
}

pub(crate) fn gnomie_roo(sk: &mut Sketch, cx: &Ctx) {
    let black = rgb(0x1E1B2E);
    let crimson = pal::CRIMSON;
    let navy = rgb(0x1E293B);
    let b = cx.back();
    let sway = (cx.t * 5.0).sin() * 1.5;
    sk.sil_ellipse(v2(b * 11.0, -8.0 + sway * 0.3), 7.0, 3.8, b * 18.0, navy);
    let fin = [
        (10.0, -8.5),
        (21.0, -17.0 + sway),
        (17.0, -8.0),
        (20.5, -1.0 + sway),
    ];
    let fin: Vec<(f32, f32)> = fin.iter().map(|&(x, y)| (x * b, y)).collect();
    sk.sil(pts(&fin), navy);
    sk.line(pts(&[(b * 8.0, -9.6), (b * 15.0, -10.2)]), 1.6, crimson);
    sk.sil_ellipse(v2(0.0, -29.0), 14.0, 13.0, 0.0, black);
    body(sk, cx, black, black, black);
    let apron = [(-5.0, -14.5), (5.0, -14.5), (6.5, -3.5), (-6.5, -3.5)];
    sk.detail(pts(&apron), pal::WHITE);
    sk.line(pts(&[(-6.5, -3.5), (6.5, -3.5)]), 1.6, pal::WHITE);
    sk.line(pts(&[(-7.0, -16.5), (7.0, -16.5)]), 1.4, pal::WHITE);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, black, 13.0);
    bangs(sk, black, -11.0, 11.0, -32.5, 3, 3.8);
    for x in [-7.3f32, 0.0, 7.3] {
        sk.detail(
            pts(&[(x - 1.2, -30.3), (x + 1.2, -30.3), (x, -28.7)]),
            crimson,
        );
    }
    side_locks(sk, black, 6.0);
    sk.ellipse(v2(-11.2, -21.6), 1.6, 1.3, 0.0, crimson);
    sk.ellipse(v2(11.2, -21.6), 1.6, 1.3, 0.0, crimson);
    for (x, y) in [(-6.0, -38.6), (0.0, -40.0), (6.0, -38.6)] {
        sk.sil_front(oval(v2(x, y), 2.6, 2.6, 0.0), pal::WHITE);
    }
}

pub(crate) fn gold_sprint(sk: &mut Sketch, cx: &Ctx) {
    let silver = rgb(0xF1F5F9);
    let ear_out = rgb(0xE2E8F0);
    let ear_in = rgb(0xFCA5A5);
    let jacket = rgb(0xB91C1C);
    let b = cx.back();
    let flow = (cx.t * 4.0).sin() * 1.5;
    sk.sil(
        pts(&[
            (-12.5, -36.0),
            (12.5, -36.0),
            (13.5 + b * 3.0, -18.0),
            (b * 8.0 + flow, -10.0),
            (-13.5 + b * 3.0, -18.0),
        ]),
        silver,
    );
    body(sk, cx, jacket, jacket, pal::WHITE);
    sk.line(pts(&[(-7.5, -17.5), (8.5, -5.0)]), 2.6, pal::GOLD);
    let ear = [(4.0, -38.5), (8.5, -52.0), (11.0, -35.0)];
    sk.sil(pts(&ear), ear_out);
    sk.sil(mirror(&ear), ear_out);
    let inner = [(5.8, -38.5), (8.4, -48.0), (9.6, -37.0)];
    sk.detail(pts(&inner), ear_in);
    sk.detail(mirror(&inner), ear_in);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    let cap = arc_pts(
        v2(0.0, -28.0),
        13.0,
        13.0,
        198f32.to_radians(),
        342f32.to_radians(),
        16,
    );
    sk.sil(cap.clone(), silver);
    bangs(sk, silver, -11.0, 11.0, -32.5, 3, 4.0);
    sk.line(
        pts(&[
            (-11.0, -32.4),
            (-7.3, -28.6),
            (-3.7, -32.4),
            (0.0, -28.6),
            (3.7, -32.4),
            (7.3, -28.6),
            (11.0, -32.4),
        ]),
        0.9,
        rgb(0xCBD5E1),
    );
    let red = rgb(0xDC2626);
    let k = v2(10.2, -43.0);
    sk.sil(
        pts(&[(k.x, k.y), (k.x + 5.0, k.y - 3.5), (k.x + 5.0, k.y + 2.5)]),
        red,
    );
    sk.sil(
        pts(&[(k.x, k.y), (k.x - 2.5, k.y - 4.5), (k.x - 3.5, k.y + 1.0)]),
        red,
    );
    sk.line(pts(&[(k.x, k.y), (k.x + 2.0, k.y + 6.0)]), 1.5, red);
    sk.circle(k, 1.4, rgb(0x991B1B));
}

pub(crate) fn shore_echo(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0x99F6E4);
    let teal = rgb(0x14B8A6);
    let gold_teal = rgb(0x2DD4BF);
    let b = cx.back();
    let sway = (cx.t * 2.5).sin() * 6.0;
    sk.sil_ellipse(v2(b * 10.0, -16.0), 6.5, 13.0, b * 28.0 + sway, hair);
    sk.sil_ellipse(v2(0.0, -27.5), 14.0, 12.5, 0.0, hair);
    body(sk, cx, rgb(0xECFEFF), rgb(0xECFEFF), teal);
    sk.sil(
        pts(&[(-9.4, -10.0), (9.4, -10.0), (11.5, -3.0), (-11.5, -3.0)]),
        teal,
    );
    let glow = 0.55 + 0.45 * (cx.t * 4.0).sin();
    let d = v2(0.0, -14.5);
    sk.detail(
        oval(d, 4.0, 4.5, 0.0),
        pal::with_alpha(pal::CYAN, 0.25 * glow),
    );
    sk.detail(
        pts(&[(0.0, -17.5), (2.2, -14.5), (0.0, -11.5), (-2.2, -14.5)]),
        pal::CYAN,
    );
    sk.circle(v2(-0.5, -15.5), 0.6, pal::WHITE);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 4, 3.0);
    side_locks(sk, hair, 9.0);
    for (x, y, s) in [(-9.5f32, -37.0f32, -1.0f32), (9.5, -37.0, 1.0)] {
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
