//! Roster rework, batch 2 (docs/roster-rework.md): Lulla-Puff, CEO-Pyon, Gloomi,
//! Pump-Kin, Silk-Bee and Coco-Goat.

use macroquad::math::{Rect, Vec2};

use super::super::palette::{self as pal, rgb};
use super::super::shapes::{arc_pts, rounded_rect_pts, v2};
use super::super::sketch::{Sketch, pts};
use super::{Ctx, Eyes, bangs, body, face, hair_cap, head, oval, side_locks};

/// Front hand position, matching the arm nubs `body` draws.
fn hand(cx: &Ctx) -> Vec2 {
    if cx.rising {
        v2(cx.f * 11.0, -17.0)
    } else {
        v2(cx.f * 10.0, -10.5)
    }
}

/// Round puff hood, triangle ears, curled forelock, a marker-pen mic and sleep bubbles.
/// nod: Pokemon (Jigglypuff)
pub(crate) fn lotl_lulu(sk: &mut Sketch, extra: &mut Sketch, cx: &Ctx) {
    let hood = rgb(0xF9A8D4);
    let dress = rgb(0xA5F3FC);
    let f = cx.f;
    body(sk, cx, dress, dress, hood);
    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[(s * 7.0, -37.0), (s * 12.5, -46.5), (s * 14.0, -36.0)]),
            hood,
        );
    }
    sk.sil_circle(v2(0.0, -28.5), 14.2, hood);
    sk.inked(oval(v2(0.0, -26.5), 11.6, 11.0, 0.0), pal::SKIN, 1.2);
    face(sk, cx, Eyes::Normal);
    let curl = [
        (f * 0.5, -40.5),
        (f * 2.0, -44.0),
        (f * 5.5, -46.5),
        (f * 9.0, -45.0),
        (f * 10.0, -42.5),
        (f * 7.5, -41.5),
        (f * 6.5, -43.5),
    ];
    sk.sil_line(pts(&curl), 2.8, hood);
    let h = hand(cx);
    let dir = if cx.rising {
        v2(f * 2.6, -6.5)
    } else {
        v2(f * 3.0, -6.0)
    };
    let tip = h + dir;
    sk.sil_line(pts(&[(h.x, h.y), (tip.x, tip.y)]), 1.8, rgb(0x374151));
    sk.sil_circle(tip, 1.7, rgb(0xF472B6));
    sk.circle(tip + v2(f * 0.9, -0.9), 0.6, rgb(0x374151));
    for (i, off) in [0.0f32, 0.35, 0.7].into_iter().enumerate() {
        let ph = (cx.t * 0.9 + off).fract();
        let a = (1.0 - ph) * 0.9;
        let c = v2(
            f * (11.0 + ph * 4.0) * if i == 1 { -1.0 } else { 1.0 },
            -40.0 - ph * 12.0,
        );
        let r = 2.2 + ph * 1.4;
        extra.ring(oval(c, r, r, 0.0), 0.9, pal::with_alpha(pal::WHITE, a));
    }
}

/// Upright bent rabbit ears, a dark hooded jacket with cornflower trim, a silver ring glint.
/// nod: Arknights (Amiya)
pub(crate) fn momo_lop(sk: &mut Sketch, cx: &Ctx) {
    let fur = rgb(0xD4A373);
    let inner = rgb(0xFBCFE8);
    let jacket = rgb(0x1F2937);
    let trim = rgb(0x60A5FA);
    let b = cx.back();
    sk.sil_circle(v2(b * 10.5, -6.5), 3.2, pal::WHITE);
    body(sk, cx, jacket, jacket, rgb(0xF8FAFC));
    sk.sil(
        pts(&[(-8.0, -21.5), (8.0, -21.5), (6.0, -16.5), (-6.0, -16.5)]),
        rgb(0x111827),
    );
    sk.line(pts(&[(0.0, -18.5), (0.0, -3.0)]), 1.0, trim);
    sk.line(pts(&[(-8.5, -3.2), (8.5, -3.2)]), 1.0, trim);
    for s in [-1.0f32, 1.0] {
        sk.sil_line(
            pts(&[
                (s * 5.0, -35.5),
                (s * 5.8, -45.0),
                (s * 6.6, -50.5),
                (s * 8.4, -52.5),
            ]),
            5.2,
            fur,
        );
        sk.line(
            pts(&[(s * 5.1, -36.5), (s * 6.0, -45.0), (s * 7.0, -50.0)]),
            1.8,
            inner,
        );
    }
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, fur, 13.0);
    bangs(sk, fur, -11.0, 11.0, -32.5, 4, 2.5);
    let h = hand(cx);
    sk.ring(oval(h + v2(0.6, 0.5), 1.8, 1.8, 0.0), 0.8, pal::SILVER);
    sk.circle(h + v2(-0.4, -0.4), 0.6, pal::WHITE);
}

/// Dusty-rose mushroom cap with pale dots, long pink hair, cube clips, a guitar headstock.
/// nod: Bocchi the Rock! (Hitori Gotoh)
pub(crate) fn shroomi(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xF472B6);
    let jacket = rgb(0xFBCFE8);
    let cap = rgb(0xF9A8D4);
    let pale = rgb(0xFDF2F8);
    let b = cx.back();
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
    sk.sil_ellipse(v2(0.0, -21.5), 12.0, 11.0, 0.0, hair);
    body(sk, cx, jacket, jacket, rgb(0x92400E));
    for s in [-1.0f32, 1.0] {
        sk.line(pts(&[(s * 6.2, -17.5), (s * 7.0, -3.5)]), 0.9, pal::WHITE);
    }
    sk.line(
        pts(&[(-4.0, -18.0), (0.0, -15.5), (4.0, -18.0)]),
        1.0,
        pal::WHITE,
    );
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[
                (s * 12.6, -32.5),
                (s * 9.6, -32.0),
                (s * 9.6, -22.0),
                (s * 11.2, -16.0),
                (s * 13.4, -20.5),
            ]),
            hair,
        );
    }
    let mut dome = arc_pts(
        v2(0.0, -34.5),
        19.0,
        13.0,
        180f32.to_radians(),
        360f32.to_radians(),
        16,
    );
    dome.push(v2(-19.0, -33.0));
    dome.push(v2(19.0, -33.0));
    sk.sil_front(dome, cap);
    sk.detail(
        pts(&[(-17.0, -34.5), (17.0, -34.5), (15.0, -32.8), (-15.0, -32.8)]),
        rgb(0xFBCFE8),
    );
    for (x, y, r) in [
        (-9.0, -40.0, 2.6),
        (2.0, -44.0, 2.2),
        (10.5, -39.0, 2.0),
        (-15.0, -36.5, 1.4),
        (15.5, -36.0, 1.2),
    ] {
        sk.circle(v2(x, y), r, pale);
    }
    sk.detail(
        rounded_rect_pts(Rect::new(-13.4, -32.6, 2.8, 2.8), 0.4),
        rgb(0xFACC15),
    );
    sk.detail(
        rounded_rect_pts(Rect::new(10.4, -33.2, 2.8, 2.8), 0.4),
        rgb(0x3B82F6),
    );
}

/// Smaller tilted pumpkin hat, side dragon horns, a leaf-tipped dragon tail, a mic,
/// strawberry-blonde hair. The tail tip is a leaf, not Vela-Vex's spade.
/// nod: Fate/Grand Order (Elizabeth Bathory, Halloween)
pub(crate) fn pump_kin(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xF2A98C);
    let pumpkin = rgb(0xF97316);
    let dress = rgb(0x3B0764);
    let f = cx.f;
    let b = cx.back();
    let sway = (cx.t * 3.0).sin() * 1.2;
    sk.sil_line(
        pts(&[(b * 6.0, -7.0), (b * 12.0, -4.0), (b * 15.5, -8.0 + sway)]),
        1.8,
        pumpkin,
    );
    let tail_tip = v2(b * 17.0, -10.0 + sway);
    sk.sil_ellipse(tail_tip, 2.6, 1.5, b * -25.0, rgb(0x22C55E));
    sk.line(
        pts(&[
            (b * 15.5, -8.0 + sway),
            (tail_tip.x + b * 1.4, tail_tip.y - 0.7),
        ]),
        0.8,
        rgb(0x15803D),
    );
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
    for s in [-1.0f32, 1.0] {
        sk.sil_line(
            pts(&[(s * 8.5, -37.5), (s * 13.0, -39.0), (s * 16.5, -37.0)]),
            2.4,
            rgb(0xFDE68A),
        );
    }
    let tilt = f * -10.0;
    let (sn, cs) = tilt.to_radians().sin_cos();
    let c = v2(0.0, -40.0);
    let at = |p: Vec2| v2(c.x + p.x * cs - p.y * sn, c.y + p.x * sn + p.y * cs);
    sk.sil_front(oval(c, 11.0, 6.2, tilt), pumpkin);
    for x in [-5.0f32, 0.0, 5.0] {
        let lo = at(v2(x * 0.8, 5.4));
        let mid = at(v2(x, 0.0));
        let hi = at(v2(x * 0.8, -5.4));
        sk.line(
            pts(&[(lo.x, lo.y), (mid.x, mid.y), (hi.x, hi.y)]),
            1.1,
            rgb(0xC2410C),
        );
    }
    let top = at(v2(0.0, -5.6));
    sk.sil(
        pts(&[
            (top.x - 1.4, top.y + 0.6),
            (top.x + 1.4, top.y + 0.6),
            (top.x + 2.3, top.y - 4.4),
            (top.x - 0.6, top.y - 4.4),
        ]),
        rgb(0x15803D),
    );
    sk.sil_ellipse(
        v2(top.x + f * 3.0, top.y - 3.4),
        3.0,
        1.5,
        f * -25.0,
        rgb(0x22C55E),
    );
    sk.line(
        pts(&[
            (top.x - 1.0, top.y - 3.0),
            (top.x - f * 3.4, top.y - 5.2),
            (top.x - f * 4.4, top.y - 2.7),
        ]),
        0.9,
        rgb(0x15803D),
    );
    let h = hand(cx);
    let mic = h + if cx.rising {
        v2(f * 2.2, -7.0)
    } else {
        v2(f * -2.0, -6.5)
    };
    sk.sil_line(pts(&[(h.x, h.y), (mic.x, mic.y)]), 1.4, rgb(0x1F2937));
    sk.sil_circle(mic, 2.2, rgb(0xCBD5E1));
    sk.ring(oval(mic, 1.4, 1.4, 0.0), 0.7, rgb(0x94A3B8));
}

/// White hood shell with two tall outward horns, honey-amber cloak, silver needle with
/// a thread loop.
/// nod: Hollow Knight: Silksong (Hornet)
pub(crate) fn honey_bun(sk: &mut Sketch, cx: &Ctx) {
    let cloak = rgb(0xF59E0B);
    let hood = rgb(0xF8FAFC);
    let horn = rgb(0xE2E8F0);
    let f = cx.f;
    body(sk, cx, cloak, cloak, rgb(0x1C1917));
    sk.line(pts(&[(-8.6, -3.0), (8.6, -3.0)]), 1.0, rgb(0xB45309));
    sk.line(
        pts(&[(-4.0, -18.3), (0.0, -14.0), (4.0, -18.3)]),
        1.2,
        rgb(0xB45309),
    );
    sk.sil_circle(v2(0.0, -28.5), 14.0, hood);
    for s in [-1.0f32, 1.0] {
        let root = s * 6.0;
        sk.sil(
            pts(&[
                (root, -40.0),
                (root + s * 1.6, -36.5),
                (s * 14.0, -45.5),
                (s * 16.5, -50.0),
                (s * 12.0, -44.5),
            ]),
            horn,
        );
    }
    sk.inked(oval(v2(0.0, -26.5), 11.0, 10.6, 0.0), pal::SKIN, 1.2);
    face(sk, cx, Eyes::Normal);
    let h = hand(cx);
    let tip = h + v2(f * 1.0, -11.0);
    sk.line(pts(&[(h.x, h.y), (tip.x, tip.y)]), 0.9, pal::SILVER);
    sk.sil_circle(tip, 0.8, pal::SILVER);
    sk.ring(
        oval(h + v2(f * 1.8, -2.2), 1.6, 2.4, f * 20.0),
        0.6,
        pal::SILVER_LIGHT,
    );
}

/// Swept-back coffee horns with a curled tip, a gold collar bell, slate-lavender hair.
/// nod: Genshin Impact (Ganyu)
pub(crate) fn overtime_oto(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xA5A9C9);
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
            pts(&[(x - 1.6, -22.3), (x + 1.6, -22.3)]),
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
    sk.sil_front(oval(v2(0.0, -16.9), 1.8, 1.8, 0.0), pal::GOLD);
    sk.line(pts(&[(-0.9, -16.1), (0.9, -16.1)]), 0.7, rgb(0xCA8A04));
    let b = cx.back();
    for s in [-1.0f32, 1.0] {
        sk.sil_line(
            pts(&[
                (s * 5.0, -37.0),
                (s * 8.0, -43.5),
                (s * 8.5 + b * 1.5, -48.5),
                (s * 6.0 + b * 2.5, -51.0),
                (s * 4.5 + b * 1.5, -48.5),
            ]),
            2.6,
            rgb(0x4E342E),
        );
    }
}
