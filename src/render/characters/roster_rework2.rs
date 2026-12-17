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

/// Round puff hood, triangle ears, curled forelock and sleep bubbles.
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

/// Long pink hair with a full top, cube clips and a pink track jacket.
/// nod: Bocchi the Rock! (Hitori Gotoh)
pub(crate) fn shroomi(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xF4A6C0);
    let jacket = rgb(0xF9A8D4);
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

/// Bright blue hair with an ahoge and long back locks, red-black curled horns, a black
/// sleeveless top with white fluffy sleeves, gold collar bell, red tassel and a recurve bow.
/// nod: Genshin Impact (Ganyu)
pub(crate) fn overtime_oto(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0x6F9DF0);
    let hair_dark = rgb(0x4F73D6);
    let highlight = rgb(0xB5D0FA);
    let black = rgb(0x1B1B26);
    let white = rgb(0xF8FAFC);
    let trim = rgb(0x6A5ACD);
    let gold = rgb(0xD4A017);
    let red = rgb(0xC0283C);
    let horn = rgb(0x8E1F3A);
    let f = cx.f;
    let b = cx.back();
    let sway = (cx.t * 2.2).sin() * 1.2;

    sk.sil(
        pts(&[
            (b * 5.0, -38.0),
            (b * 14.0, -34.0),
            (b * 19.0 + sway, -20.0),
            (b * 17.0 + sway, -9.0),
            (b * 11.0, -17.0),
            (b * 7.0, -24.0),
        ]),
        hair,
    );
    sk.line(
        pts(&[
            (b * 13.0, -30.0),
            (b * 16.5 + sway, -19.0),
            (b * 15.5 + sway, -11.0),
        ]),
        0.9,
        hair_dark,
    );

    body(sk, cx, black, white, black);
    sk.detail(pts(&[(-4.0, -18.5), (4.0, -18.5), (0.0, -11.0)]), white);
    sk.detail(
        rounded_rect_pts(Rect::new(-2.4, -11.8, 4.8, 3.4), 0.8),
        gold,
    );
    sk.line(pts(&[(0.0, -8.5), (-1.0, -3.5)]), 1.0, red);
    sk.line(pts(&[(0.0, -8.5), (1.2, -4.0)]), 1.0, red);
    sk.circle(v2(0.0, -10.2), 1.1, red);
    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[
                (s * 8.0, -17.5),
                (s * 13.5, -16.0),
                (s * 14.5, -9.0),
                (s * 10.5, -10.0),
            ]),
            white,
        );
        sk.line(pts(&[(s * 10.5, -9.8), (s * 14.4, -9.0)]), 1.2, trim);
    }

    let h = hand(cx);
    sk.sil_circle(h, 2.2, black);
    let bow: Vec<Vec2> = super::super::shapes::arc_pts(
        v2(h.x, h.y - 1.0),
        3.6,
        11.0,
        -85f32.to_radians(),
        85f32.to_radians(),
        10,
    )
    .into_iter()
    .map(|p| v2(h.x + f * (p.x - h.x), p.y))
    .collect();
    let (top, bot) = (bow[0], bow[bow.len() - 1]);
    sk.sil_line(bow, 1.6, rgb(0xC9B8F2));
    sk.line(pts(&[(top.x, top.y), (bot.x, bot.y)]), 0.5, white);
    sk.circle(h + v2(f * 0.5, -1.0), 1.4, gold);

    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    sk.line(
        pts(&[(-8.8, -36.8), (-5.8, -39.4), (-2.0, -40.4)]),
        1.2,
        highlight,
    );
    bangs(sk, hair, -11.0, 11.0, -32.5, 5, 3.4);
    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[
                (s * 11.8, -35.0),
                (s * 13.5, -28.0),
                (s * 12.0, -21.0),
                (s * 9.0, -27.0),
            ]),
            hair,
        );
    }
    sk.sil_line(
        pts(&[(0.0, -40.5), (f * 2.0, -46.0), (f * 5.5, -47.5)]),
        1.8,
        hair,
    );
    sk.sil_front(oval(v2(0.0, -16.9), 1.8, 1.8, 0.0), gold);
    sk.line(pts(&[(-0.9, -16.1), (0.9, -16.1)]), 0.7, rgb(0x92400E));

    for s in [-1.0f32, 1.0] {
        sk.sil_line(
            pts(&[
                (s * 7.0, -39.0),
                (s * 12.0, -41.5),
                (s * 14.5, -45.0),
                (s * 13.0, -48.0),
                (s * 10.8, -46.5),
            ]),
            2.8,
            horn,
        );
        sk.line(pts(&[(s * 13.0, -48.0), (s * 10.8, -46.5)]), 1.6, black);
    }
}
