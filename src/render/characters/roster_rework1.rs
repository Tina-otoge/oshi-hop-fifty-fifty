//! Roster rework batch 1 (docs/roster-rework.md): Fifty-Fifi, Koko-Nocrit, Kaboomin,
//! Glam-Bot and Oni-Giri.

use macroquad::math::{Rect, Vec2};

use super::super::palette::{self as pal, rgb};
use super::super::shapes::{rounded_rect_pts, star_pts, v2};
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

// nod: Re:Zero (Rem)
pub(crate) fn fifty_fifi(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0x818CF8);
    let dress = rgb(0x27272A);
    let white = rgb(0xF8FAFC);
    let f = cx.f;
    body(sk, cx, dress, dress, dress);
    sk.detail(pts(&[(-5.0, -18.5), (0.0, -13.5), (5.0, -18.5)]), white);
    sk.line(pts(&[(-8.6, -3.0), (8.6, -3.0)]), 1.2, white);
    let bow = rgb(0x6366F1);
    sk.sil(pts(&[(0.0, -15.6), (-4.0, -17.2), (-3.6, -13.8)]), bow);
    sk.sil(pts(&[(0.0, -15.6), (4.0, -17.2), (3.6, -13.8)]), bow);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.8, 4, 2.8);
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
    sk.sil(
        pts(&[(-1.6, -40.0), (1.6, -40.0), (0.0, -44.5)]),
        pal::WHITE,
    );
    let clip = v2(f * 7.0, -35.0);
    sk.line(
        pts(&[(clip.x - 1.5, clip.y - 1.5), (clip.x + 1.5, clip.y + 1.5)]),
        1.2,
        white,
    );
    sk.line(
        pts(&[(clip.x - 1.5, clip.y + 1.5), (clip.x + 1.5, clip.y - 1.5)]),
        1.2,
        white,
    );
}

// nod: Genshin Impact (Sangonomiya Kokomi)
pub(crate) fn koko_nocrit(sk: &mut Sketch, extra: &mut Sketch, cx: &Ctx) {
    let periwinkle = rgb(0xA5B4FC);
    let fin = rgb(0x818CF8);
    let cream = rgb(0xEEF2FF);
    let peach = rgb(0xFDBA74);
    let f = cx.f;
    let b = cx.back();
    body(sk, cx, periwinkle, periwinkle, fin);
    sk.sil_ellipse(v2(0.0, -29.0), 14.2, 10.5, 0.0, periwinkle);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, peach, 13.0);
    bangs(sk, peach, -11.0, 11.0, -32.5, 3, 3.0);
    sk.sil_front(
        pts(&[
            (-8.0, -19.5),
            (8.0, -19.5),
            (11.5, -13.0),
            (9.5, -9.5),
            (-9.5, -9.5),
            (-11.5, -13.0),
        ]),
        cream,
    );
    sk.line(pts(&[(-9.5, -10.0), (9.5, -10.0)]), 1.2, periwinkle);
    sk.sil_front(
        pts(&[
            (f * 5.6, -40.4),
            (f * 9.6, -45.2),
            (f * 12.6, -35.8),
            (f * 7.0, -34.4),
        ]),
        fin,
    );
    sk.circle(v2(f * 8.4, -33.4), 1.3, pal::WHITE);
    let bob = (cx.t * 2.2).sin() * 1.8;
    let j = v2(b * 16.0, -37.0 + bob);
    extra.sil_circle(j, 4.0, cream);
    for k in 0..3 {
        let x = j.x + (k as f32 - 1.0) * 2.2;
        let wig = (cx.t * 3.0 + k as f32).sin() * 0.8;
        extra.line(
            pts(&[(x, j.y + 3.2), (x + wig, j.y + 5.4), (x - wig, j.y + 7.4)]),
            1.0,
            periwinkle,
        );
    }
}

// nod: KonoSuba (Megumin)
pub(crate) fn kaboomin(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0x2B1B17);
    let dress = rgb(0xB91C1C);
    let gold = rgb(0xD4A017);
    let hat = rgb(0x1C1917);
    let band = rgb(0xB91C1C);
    let cape = rgb(0x1C1917);
    let f = cx.f;
    let b = cx.back();
    sk.sil_line(
        pts(&[(b * 13.0, -4.0), (b * 13.0, -45.0)]),
        2.2,
        rgb(0x5B3A29),
    );
    sk.sil_circle(v2(b * 13.0, -49.5), 4.5, dress);
    sk.sil_ellipse(v2(0.0, -22.0), 13.5, 11.0, 0.0, hair);
    body(sk, cx, dress, dress, rgb(0x27272A));
    sk.sil(
        pts(&[
            (-8.0, -19.5),
            (8.0, -19.5),
            (12.5, -11.5),
            (10.0, -8.0),
            (-10.0, -8.0),
            (-12.5, -11.5),
        ]),
        cape,
    );
    sk.line(pts(&[(-10.2, -8.4), (10.2, -8.4)]), 1.4, dress);
    sk.line(pts(&[(-4.0, -18.0), (0.0, -13.5), (4.0, -18.0)]), 1.0, gold);
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 3, 3.0);
    side_locks(sk, hair, 11.0);
    sk.sil_front(oval(v2(0.0, -35.5), 19.0, 3.6, f * -6.0), hat);
    sk.sil_front(
        pts(&[(-8.5, -37.0), (8.5, -37.0), (4.5, -48.0), (-3.5, -48.0)]),
        hat,
    );
    sk.sil_front(pts(&[(-3.5, -48.5), (4.5, -48.5), (b * 10.0, -55.0)]), hat);
    sk.detail(
        pts(&[(-8.2, -38.8), (8.2, -38.8), (7.6, -41.0), (-7.6, -41.0)]),
        band,
    );
    sk.line(pts(&[(-9.4, -5.2), (9.4, -5.2)]), 1.2, gold);
}

// nod: Undertale (Mettaton)
pub(crate) fn glam_bot(sk: &mut Sketch, cx: &Ctx) {
    let chassis = rgb(0xE5E7EB);
    let magenta = rgb(0xDB2777);
    let joint = rgb(0x64748B);
    let f = cx.f;
    body(sk, cx, chassis, magenta, joint);
    sk.detail(
        rounded_rect_pts(Rect::new(-5.0, -16.0, 10.0, 7.0), 1.5),
        magenta,
    );
    let heart = rgb(0xF472B6);
    sk.circle(v2(-1.1, -13.6), 1.1, heart);
    sk.circle(v2(1.1, -13.6), 1.1, heart);
    sk.detail(pts(&[(-2.2, -13.3), (2.2, -13.3), (0.0, -10.5)]), heart);
    let h = hand(cx);
    let mic = h + v2(f * 2.0, -4.6);
    sk.sil_line(pts(&[(h.x, h.y + 1.8), (mic.x, mic.y)]), 1.8, rgb(0x374151));
    sk.sil_circle(mic, 2.8, rgb(0x1F2937));
    sk.detail(
        rounded_rect_pts(Rect::new(mic.x - 2.2, mic.y - 1.1, 4.4, 2.0), 0.6),
        pal::with_alpha(rgb(0xCBD5E1), 0.85),
    );
    let lamp = f * -2.0;
    sk.sil_line(pts(&[(0.0, -41.0), (lamp, -45.0)]), 1.4, joint);
    sk.sil(
        pts(&[
            (lamp - 3.2, -45.0),
            (lamp + 3.2, -45.0),
            (lamp + 2.0, -49.5),
            (lamp - 2.0, -49.5),
        ]),
        rgb(0x991B1B),
    );
    sk.detail(
        pts(&[
            (lamp - 2.6, -45.8),
            (lamp + 2.6, -45.8),
            (lamp + 1.7, -48.6),
            (lamp - 1.7, -48.6),
        ]),
        rgb(0xDC2626),
    );
    sk.sil(
        rounded_rect_pts(Rect::new(-13.0, -41.0, 26.0, 24.0), 5.0),
        chassis,
    );
    for s in [-1.0f32, 1.0] {
        sk.sil_circle(v2(s * 13.5, -29.0), 2.6, magenta);
    }
    sk.inked(
        rounded_rect_pts(Rect::new(-10.0, -35.0, 20.0, 15.0), 3.0),
        pal::CYAN_LIGHT,
        1.0,
    );
    for s in [-1.0f32, 1.0] {
        sk.circle(v2(s * 5.0, -18.6), 1.6, joint);
    }
    face(sk, cx, Eyes::Normal);
    sk.detail(
        rounded_rect_pts(Rect::new(-12.0, -40.0, 24.0, 4.0), 2.0),
        magenta,
    );
}

// nod: Demon Slayer (Nezuko Kamado)
pub(crate) fn oni_giri(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0x1D4ED8);
    let peach = rgb(0xFDBA74);
    let haori = rgb(0xDC2626);
    let wood = rgb(0x92400E);
    let b = cx.back();
    sk.sil(
        rounded_rect_pts(Rect::new(b * 12.0 - 6.0, -21.0, 12.0, 15.0), 1.6),
        wood,
    );
    body(sk, cx, haori, haori, wood);
    sk.line(pts(&[(-2.6, -18.5), (b * 3.0, -8.0)]), 1.8, rgb(0x57534E));
    sk.line(pts(&[(2.6, -18.5), (b * 7.0, -9.5)]), 1.8, rgb(0x57534E));
    let white = rgb(0xF8FAFC);
    for (x, y) in [(-5.5f32, -13.5f32), (5.8, -9.5)] {
        sk.ring(star_pts(v2(x, y), 2.0, 0.8, 6, 0.0), 0.7, white);
    }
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
    sk.sil(
        pts(&[(b * 7.0, -38.5), (b * 14.5, -42.0), (b * 12.0, -33.5)]),
        hair,
    );
    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.6, 3, 2.6);
    for i in [0, 2] {
        let x = -11.0 + 7.33 * i as f32;
        sk.detail(
            pts(&[(x + 0.4, -31.8), (x + 7.0, -31.8), (x + 3.7, -29.4)]),
            peach,
        );
    }
    sk.sil_front(
        rounded_rect_pts(Rect::new(-6.8, -23.0, 13.6, 6.0), 1.8),
        rgb(0x65A30D),
    );
}
