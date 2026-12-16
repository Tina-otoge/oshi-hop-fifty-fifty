//! Roster rework, batch 2 (docs/roster-rework.md): Lulla-Puff, CEO-Pyon, Gloomi
//! and Coco-Goat.

use macroquad::math::{Rect, Vec2};

use super::super::palette::{self as pal, rgb};
use super::super::shapes::{rounded_rect_pts, v2};
use super::super::sketch::{Sketch, pts};
use super::{Ctx, Eyes, bangs, body, face, hair_cap, head, oval};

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

/// Long pink hair with a full top, cube clips, a pink track jacket, a guitar headstock.
/// nod: Bocchi the Rock! (Hitori Gotoh)
pub(crate) fn shroomi(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xF4A6C0);
    let jacket = rgb(0xF9A8D4);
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
    sk.sil_ellipse(v2(0.0, -36.0), 11.0, 6.0, 0.0, hair);
    bangs(sk, hair, -11.0, 11.0, -32.5, 4, 2.8);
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
    sk.detail(
        rounded_rect_pts(Rect::new(-11.4, -37.0, 2.8, 2.8), 0.4),
        rgb(0xFACC15),
    );
    sk.detail(
        rounded_rect_pts(Rect::new(8.6, -37.4, 2.8, 2.8), 0.4),
        rgb(0x3B82F6),
    );
}

/// Swept-back crimson-black horns with a curled tip, pale ice-blue hair with lighter
/// highlights, a navy outfit with white and gold accents, a gold collar bell.
/// nod: Genshin Impact (Ganyu)
pub(crate) fn overtime_oto(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xA7C7E7);
    let highlight = rgb(0xDCEBFA);
    let navy = rgb(0x1F2937);
    let white = rgb(0xF8FAFC);
    let gold = rgb(0xD4A017);
    body(sk, cx, navy, navy, rgb(0x111827));
    sk.detail(pts(&[(-4.0, -18.5), (4.0, -18.5), (0.0, -11.0)]), white);
    sk.detail(
        pts(&[
            (-1.2, -17.5),
            (1.2, -17.5),
            (1.8, -9.0),
            (0.0, -7.5),
            (-1.8, -9.0),
        ]),
        gold,
    );
    sk.line(pts(&[(-4.5, -18.0), (-5.0, -10.5)]), 0.8, white);
    sk.detail(
        rounded_rect_pts(Rect::new(-7.0, -10.5, 4.0, 5.0), 0.8),
        white,
    );
    let h = hand(cx);
    sk.sil(
        rounded_rect_pts(Rect::new(h.x - 2.75, h.y - 1.5, 5.5, 6.0), 1.0),
        white,
    );
    sk.ring(oval(h + v2(cx.f * 3.6, 1.5), 1.6, 1.6, 0.0), 0.9, white);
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
    sk.line(
        pts(&[(-8.8, -36.8), (-5.8, -39.4), (-2.0, -40.4)]),
        1.4,
        highlight,
    );
    sk.line(
        pts(&[(9.0, -36.4), (6.4, -39.0), (3.2, -40.1)]),
        1.0,
        highlight,
    );
    bangs(sk, hair, -11.0, 11.0, -32.5, 5, 2.6);
    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[(s * 11.5, -35.0), (s * 15.0, -36.0), (s * 12.5, -32.0)]),
            hair,
        );
    }
    sk.sil_front(oval(v2(0.0, -16.9), 1.8, 1.8, 0.0), gold);
    sk.line(pts(&[(-0.9, -16.1), (0.9, -16.1)]), 0.7, rgb(0x92400E));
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
            rgb(0x4A1D2B),
        );
    }
}
