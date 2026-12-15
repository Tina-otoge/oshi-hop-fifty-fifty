//! Roster batch 1 recipes (DESIGN-ROSTER §2): Momo-Lop, Shroomi, Pump-Kin, Honey-Bun,
//! Overtime-Oto, Beep-Ko, Oni-Giri, Lotl-Lulu, Kuji-Ra and Hazel-Hex.

use macroquad::math::Rect;

use super::super::palette::{self as pal, rgb};
use super::super::shapes::{arc_pts, rounded_rect_pts, v2};
use super::super::sketch::{Sketch, pts};
use super::{Ctx, Eyes, bangs, body, face, hair_cap, head, oval, side_locks};

/// Front hand position, matching the arm nubs `body` draws.
fn hand(cx: &Ctx) -> macroquad::math::Vec2 {
    if cx.rising {
        v2(cx.f * 11.0, -17.0)
    } else {
        v2(cx.f * 10.0, -10.5)
    }
}

pub(crate) fn momo_lop(sk: &mut Sketch, cx: &Ctx) {
    let fur = rgb(0xD4A373);
    let overalls = rgb(0x60A5FA);
    let inner = rgb(0xFBCFE8);
    let b = cx.back();
    sk.sil_circle(v2(b * 10.5, -6.5), 3.2, pal::WHITE);
    body(sk, cx, rgb(0xFEF3C7), rgb(0xFEF3C7), rgb(0xF8FAFC));
    sk.detail(
        pts(&[
            (-9.4, -12.0),
            (9.4, -12.0),
            (10.0, -5.0),
            (8.5, -2.5),
            (-8.5, -2.5),
            (-10.0, -5.0),
        ]),
        overalls,
    );
    sk.detail(
        pts(&[(-5.0, -17.0), (5.0, -17.0), (5.0, -12.0), (-5.0, -12.0)]),
        overalls,
    );
    sk.line(pts(&[(-5.0, -17.0), (-6.5, -18.5)]), 1.2, overalls);
    sk.line(pts(&[(5.0, -17.0), (6.5, -18.5)]), 1.2, overalls);
    let f = cx.f;
    sk.detail(
        pts(&[(f * 2.2, -16.5), (f * 4.2, -16.5), (f * 3.2, -13.0)]),
        rgb(0xF97316),
    );
    sk.line(
        pts(&[(f * 3.2, -16.5), (f * 3.2, -18.0)]),
        1.0,
        rgb(0x22C55E),
    );
    sk.sil_ellipse(v2(f * 5.5, -46.5), 3.4, 9.0, f * -10.0, fur);
    sk.ellipse(v2(f * 5.5, -46.0), 1.6, 6.5, f * -10.0, inner);
    let lop_rot = b * -55.0 + (cx.t * 3.0).sin() * 6.0;
    sk.sil_ellipse(v2(b * 13.5, -34.0), 3.4, 8.5, lop_rot, fur);
    sk.ellipse(v2(b * 13.5, -34.0), 1.6, 6.0, lop_rot, inner);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, fur, 13.0);
    bangs(sk, fur, -11.0, 11.0, -32.5, 4, 2.5);
    for s in [-1.0f32, 1.0] {
        sk.ellipse(v2(s * 11.2, -27.0), 1.8, 3.6, s * -8.0, fur);
    }
}

pub(crate) fn shroomi(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xFEF3C7);
    let dress = rgb(0xF5F5F4);
    let vest = rgb(0x16A34A);
    body(sk, cx, dress, dress, rgb(0x92400E));
    for s in [-1.0f32, 1.0] {
        let mut v = pts(&[
            (-7.0, -18.5),
            (-2.5, -18.5),
            (-3.5, -6.0),
            (-9.6, -6.0),
            (-9.2, -15.0),
        ]);
        if s < 0.0 {
            v = v.iter().rev().map(|p| v2(-p.x, p.y)).collect();
        }
        sk.detail(v, vest);
    }
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    side_locks(sk, hair, 7.0);
    let mut cap = arc_pts(
        v2(0.0, -34.5),
        19.0,
        13.0,
        180f32.to_radians(),
        360f32.to_radians(),
        16,
    );
    cap.push(v2(-19.0, -33.0));
    cap.push(v2(19.0, -33.0));
    sk.sil_front(cap, rgb(0xDC2626));
    sk.detail(
        pts(&[(-17.0, -34.5), (17.0, -34.5), (15.0, -32.8), (-15.0, -32.8)]),
        rgb(0xFDE68A),
    );
    for (x, y, r) in [
        (-9.0, -40.0, 2.6),
        (2.0, -44.0, 2.2),
        (10.5, -39.0, 2.0),
        (-15.0, -36.5, 1.4),
        (15.5, -36.0, 1.2),
    ] {
        sk.circle(v2(x, y), r, pal::WHITE);
    }
}

pub(crate) fn pump_kin(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xFEF08A);
    let pumpkin = rgb(0xF97316);
    let dress = rgb(0x3B0764);
    body(sk, cx, dress, dress, pumpkin);
    sk.detail(
        pts(&[(-8.7, -5.0), (8.7, -5.0), (8.5, -2.5), (-8.5, -2.5)]),
        pumpkin,
    );
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 4, 2.8);
    side_locks(sk, hair, 8.0);
    sk.sil_front(oval(v2(0.0, -40.0), 12.5, 7.0, 0.0), pumpkin);
    for x in [-6.0f32, 0.0, 6.0] {
        sk.line(
            pts(&[(x * 0.8, -46.5), (x, -40.0), (x * 0.8, -33.8)]),
            1.1,
            rgb(0xC2410C),
        );
    }
    sk.sil(
        pts(&[(-1.5, -46.0), (1.5, -46.0), (2.5, -50.5), (-0.5, -50.5)]),
        rgb(0x15803D),
    );
    let f = cx.f;
    sk.sil_ellipse(v2(f * 3.5, -49.0), 3.0, 1.5, f * -25.0, rgb(0x22C55E));
    sk.line(
        pts(&[(-1.0, -49.0), (-4.0, -51.0), (-5.0, -48.5)]),
        0.9,
        rgb(0x15803D),
    );
}

pub(crate) fn honey_bun(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xF59E0B);
    let yellow = rgb(0xFACC15);
    let black = rgb(0x1C1917);
    let flap = 1.0 + (cx.t * 30.0).sin() * 0.12;
    for s in [-1.0f32, 1.0] {
        sk.sil_ellipse(
            v2(s * 11.5, -20.0),
            3.8 * flap,
            7.0,
            s * -35.0,
            rgb(0xE0F2FE),
        );
    }
    body(sk, cx, yellow, yellow, black);
    sk.detail(
        pts(&[(-9.2, -14.5), (9.2, -14.5), (9.6, -12.0), (-9.6, -12.0)]),
        black,
    );
    sk.detail(
        pts(&[(-8.2, -8.0), (8.2, -8.0), (8.5, -5.5), (-8.5, -5.5)]),
        black,
    );
    let b = cx.back();
    sk.sil(
        pts(&[(b * 9.0, -5.0), (b * 13.0, -3.5), (b * 9.0, -2.0)]),
        black,
    );
    for s in [-1.0f32, 1.0] {
        sk.sil_line(
            pts(&[(s * 3.0, -39.0), (s * 6.0, -46.0), (s * 8.0, -48.0)]),
            1.4,
            black,
        );
        sk.sil_circle(v2(s * 8.0, -48.5), 2.0, yellow);
    }
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 5, 2.5);
    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[
                (s * 12.6, -32.0),
                (s * 9.4, -31.8),
                (s * 9.8, -22.0),
                (s * 13.6, -21.5),
            ]),
            hair,
        );
    }
}

pub(crate) fn overtime_oto(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0x1E293B);
    let suit = rgb(0x475569);
    body(sk, cx, suit, suit, rgb(0x1F2937));
    sk.detail(
        pts(&[(-4.0, -18.5), (4.0, -18.5), (0.0, -11.0)]),
        pal::WHITE,
    );
    sk.detail(
        pts(&[
            (-1.2, -17.5),
            (1.2, -17.5),
            (1.8, -9.0),
            (0.0, -7.5),
            (-1.8, -9.0),
        ]),
        rgb(0x2563EB),
    );
    sk.line(pts(&[(-4.5, -18.0), (-5.0, -10.5)]), 0.8, rgb(0xEF4444));
    sk.detail(
        rounded_rect_pts(Rect::new(-7.0, -10.5, 4.0, 5.0), 0.8),
        pal::WHITE,
    );
    let h = hand(cx);
    sk.sil(
        rounded_rect_pts(Rect::new(h.x - 2.75, h.y - 1.5, 5.5, 6.0), 1.0),
        rgb(0xF8FAFC),
    );
    sk.ring(
        oval(h + v2(cx.f * 3.6, 1.5), 1.6, 1.6, 0.0),
        0.9,
        rgb(0xF8FAFC),
    );
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    let dx = 2.0 * cx.f;
    for side in [-1.0f32, 1.0] {
        let x = side * 4.5 + dx;
        // Below the eye zone (the recipe's -23.4 edge would clip it).
        sk.line(
            pts(&[(x - 1.6, -22.6), (x + 1.6, -22.6)]),
            0.8,
            pal::with_alpha(rgb(0xA5B4FC), 0.7),
        );
    }
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 5, 2.6);
    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[(s * 11.5, -35.0), (s * 15.0, -36.0), (s * 12.5, -32.0)]),
            hair,
        );
    }
    let wob = (cx.t * 6.0).sin() * 1.0;
    sk.sil_line(
        pts(&[(1.0, -40.0), (3.0, -47.0), (7.0, -49.5 + wob), (6.0, -46.0)]),
        1.8,
        hair,
    );
}

pub(crate) fn beep_ko(sk: &mut Sketch, cx: &Ctx) {
    let chassis = rgb(0xE5E7EB);
    let orange = rgb(0xF97316);
    let joint = rgb(0x64748B);
    body(sk, cx, chassis, orange, joint);
    sk.detail(
        rounded_rect_pts(Rect::new(-5.0, -16.0, 10.0, 7.0), 1.5),
        orange,
    );
    for (x, c) in [(-2.5, 0xFDE047), (0.0, 0x22D3EE), (2.5, 0xA3E635)] {
        sk.circle(v2(x, -12.5), 0.9, rgb(c));
    }
    let f = cx.f;
    sk.sil_line(pts(&[(0.0, -41.0), (f * -2.0, -47.0)]), 1.4, joint);
    let blink = cx.t % 1.0 < 0.15;
    sk.sil_circle(
        v2(f * -2.0, -48.5),
        2.2,
        if blink { rgb(0xFDE047) } else { orange },
    );
    sk.sil(
        rounded_rect_pts(Rect::new(-13.0, -41.0, 26.0, 24.0), 5.0),
        chassis,
    );
    for s in [-1.0f32, 1.0] {
        sk.sil_circle(v2(s * 13.5, -29.0), 2.6, orange);
    }
    sk.inked(
        rounded_rect_pts(Rect::new(-10.0, -35.0, 20.0, 15.0), 3.0),
        rgb(0xCFFAFE),
        1.0,
    );
    face(sk, cx, Eyes::Normal);
    sk.detail(
        rounded_rect_pts(Rect::new(-12.0, -40.0, 24.0, 4.0), 2.0),
        orange,
    );
}

pub(crate) fn oni_giri(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0x1D4ED8);
    let haori = rgb(0xDC2626);
    body(sk, cx, haori, haori, rgb(0x92400E));
    sk.line(
        pts(&[(-5.0, -18.5), (0.0, -12.0), (5.0, -18.5)]),
        2.0,
        rgb(0xFEF3C7),
    );
    sk.detail(
        pts(&[(-9.0, -10.0), (9.0, -10.0), (9.2, -7.5), (-9.2, -7.5)]),
        rgb(0x1C1917),
    );
    let h = hand(cx) + v2(cx.f * 2.0, 0.0);
    sk.sil(
        pts(&[
            (h.x, h.y - 6.0),
            (h.x + 5.0, h.y + 3.0),
            (h.x - 5.0, h.y + 3.0),
        ]),
        pal::WHITE,
    );
    sk.detail(
        pts(&[
            (h.x - 3.2, h.y + 0.5),
            (h.x + 3.2, h.y + 0.5),
            (h.x + 3.6, h.y + 3.0),
            (h.x - 3.6, h.y + 3.0),
        ]),
        rgb(0x1C1917),
    );
    let b = cx.back();
    sk.sil(
        pts(&[(b * 8.0, -38.0), (b * 14.0, -41.0), (b * 11.5, -35.0)]),
        hair,
    );
    sk.sil(
        pts(&[(b * 11.0, -34.0), (b * 16.0, -33.0), (b * 12.5, -30.5)]),
        hair,
    );
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    let f = cx.f;
    sk.detail(
        pts(&[(f * 0.8, -21.2), (f * 1.8, -21.2), (f * 1.3, -19.9)]),
        pal::WHITE,
    );
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 4, 3.0);
    for s in [-1.0f32, 1.0] {
        sk.sil_front(
            pts(&[(s * 3.0, -39.0), (s * 7.5, -39.5), (s * 5.5, -46.0)]),
            rgb(0xFEF3C7),
        );
        sk.line(
            pts(&[(s * 3.0, -39.0), (s * 7.5, -39.5)]),
            1.0,
            rgb(0xFCD34D),
        );
    }
}

pub(crate) fn lotl_lulu(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xFBCFE8);
    let gill = rgb(0xEC4899);
    let inner = rgb(0xF9A8D4);
    let b = cx.back();
    let rot = b * -15.0 + (cx.t * 4.0).sin() * 8.0;
    sk.sil_ellipse(v2(b * 12.0, -7.0), 7.5, 3.5, rot, hair);
    sk.line(pts(&[(b * 5.0, -8.5), (b * 18.0, -8.5)]), 1.0, inner);
    body(sk, cx, rgb(0xA5F3FC), rgb(0xA5F3FC), rgb(0xF9A8D4));
    sk.circle(v2(-4.0, -12.0), 1.0, pal::WHITE);
    sk.circle(v2(4.0, -7.0), 1.0, pal::WHITE);
    // (root x, root y, tip x, tip y, phase) for the three gills, mirrored per side.
    let fronds = [
        (11.0, -31.0, 18.0, -37.0, 0.0f32),
        (12.0, -28.0, 19.5, -28.5, 1.0),
        (11.0, -25.0, 18.0, -20.0, 2.0),
    ];
    for s in [-1.0f32, 1.0] {
        for (x0, y0, x1, y1, i) in fronds {
            let wig = (cx.t * 5.0 + i).sin() * 0.8;
            let a = v2(s * x0, y0);
            let tip = v2(s * x1, y1 + wig);
            sk.sil_line(pts(&[(a.x, a.y), (tip.x, tip.y)]), 2.6, gill);
            sk.sil_circle(tip, 1.8, gill);
            sk.line(pts(&[(a.x, a.y), (tip.x, tip.y)]), 1.0, inner);
        }
    }
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 3, 3.0);
    side_locks(sk, hair, 6.0);
}

pub(crate) fn kuji_ra(sk: &mut Sketch, cx: &Ctx) {
    let hood = rgb(0xA5B4FC);
    let fin = rgb(0x818CF8);
    let belly = rgb(0xEEF2FF);
    let pleat = rgb(0xC7D2FE);
    let b = cx.back();
    let sway = (cx.t * 3.0).sin() * 1.2;
    sk.sil_ellipse(v2(b * 11.0, -9.0), 5.0, 3.0, b * -30.0, hood);
    sk.sil(
        pts(&[
            (b * 14.0, -12.0),
            (b * 21.0, -17.0 + sway),
            (b * 18.5, -11.5),
        ]),
        hood,
    );
    sk.sil(
        pts(&[(b * 14.0, -12.0), (b * 21.0, -7.5 + sway), (b * 17.0, -7.0)]),
        hood,
    );
    body(sk, cx, hood, hood, fin);
    sk.ellipse(v2(0.0, -9.5), 6.5, 6.0, 0.0, belly);
    for y in [-12.0f32, -9.5, -7.0] {
        sk.line(pts(&[(-3.5, y), (3.5, y)]), 0.7, pleat);
    }
    sk.circle(v2(0.0, -16.8), 1.8, pal::GOLD);
    sk.ring(oval(v2(0.0, -16.8), 1.8, 1.8, 0.0), 0.6, rgb(0xD97706));
    let f = cx.f;
    sk.sil(
        pts(&[(f * -2.0, -40.0), (f * 2.2, -40.5), (f * 8.0, -57.5)]),
        rgb(0xFEF3C7),
    );
    for k in 0..3 {
        let t = 0.35 + k as f32 * 0.18;
        let x = f * (-2.0 + (2.2 - -2.0) * t + (8.0 - 2.2) * t);
        let y = -40.0 + (-57.5 - -40.0) * t;
        sk.line(
            pts(&[(x - 1.5, y + 0.5), (x + 1.5, y - 1.5)]),
            0.8,
            rgb(0xD6B48A),
        );
    }
    sk.sil_ellipse(v2(0.0, -29.5), 15.0, 14.5, 0.0, hood);
    for s in [-1.0f32, 1.0] {
        sk.sil_ellipse(v2(s * 15.5, -24.0), 2.4, 4.6, s * 35.0, fin);
    }
    sk.circle(v2(-12.5, -35.0), 1.3, fin);
    sk.circle(v2(-9.0, -39.0), 1.3, fin);
    sk.circle(v2(12.5, -35.0), 1.3, fin);
    sk.inked(oval(v2(0.0, -26.0), 11.0, 10.4, 0.0), pal::SKIN, 1.2);
    face(sk, cx, Eyes::Normal);
    let cap = arc_pts(
        v2(0.0, -27.0),
        11.0,
        10.4,
        200f32.to_radians(),
        340f32.to_radians(),
        14,
    );
    sk.detail(cap, rgb(0xFDE68A));
    bangs(sk, rgb(0xFDE68A), -10.4, 10.4, -31.0, 4, 1.4);
}

pub(crate) fn hazel_hex(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xC2410C);
    let hat = rgb(0x581C87);
    let f = cx.f;
    let b = cx.back();
    sk.sil_line(
        pts(&[(f * 10.0, -26.0), (b * 12.0, -3.0)]),
        2.0,
        rgb(0x92400E),
    );
    sk.sil(
        pts(&[
            (b * 10.0, -5.0),
            (b * 14.0, -6.0),
            (b * 19.0, 1.0),
            (b * 12.0, 2.0),
        ]),
        rgb(0xFCD34D),
    );
    sk.line(
        pts(&[(b * 9.5, -4.5), (b * 14.5, -5.5)]),
        1.4,
        rgb(0xB45309),
    );
    sk.sil_ellipse(v2(0.0, -22.0), 13.5, 11.0, 0.0, hair);
    body(sk, cx, rgb(0x7E22CE), rgb(0x7E22CE), rgb(0x3B0764));
    sk.sil(
        pts(&[(-9.0, -19.5), (9.0, -19.5), (12.0, -12.0), (-12.0, -12.0)]),
        rgb(0x581C87),
    );
    sk.line(pts(&[(-12.0, -12.0), (12.0, -12.0)]), 1.2, pal::GOLD);
    sk.circle(v2(0.0, -18.0), 1.4, pal::GOLD);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 4, 3.0);
    side_locks(sk, hair, 11.0);
    sk.sil_front(oval(v2(0.0, -35.5), 17.0, 3.6, f * -6.0), hat);
    sk.sil_front(
        pts(&[(-8.5, -37.0), (8.5, -37.0), (4.5, -48.0), (-3.5, -48.0)]),
        hat,
    );
    sk.sil_front(pts(&[(-3.5, -48.5), (4.5, -48.5), (b * 10.0, -55.0)]), hat);
    sk.detail(
        pts(&[(-8.2, -38.8), (8.2, -38.8), (7.6, -41.0), (-7.6, -41.0)]),
        pal::GOLD,
    );
    sk.circle(v2(f * -3.0, -44.0), 1.8, rgb(0xFEF08A));
    sk.circle(v2(f * -2.2, -44.6), 1.5, hat);
}
