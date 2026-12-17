//! New oshi (docs/roster-rework.md): Vamp-Pip, Peli-Can and Chen-Ching.

use std::f32::consts::TAU;

use macroquad::math::{Rect, Vec2};

use super::super::palette::{self as pal, rgb};
use super::super::shapes::{rounded_rect_pts, v2};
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

/// `p` rotated about `c` by `deg` (screen coords, y down).
fn spun(p: Vec2, c: Vec2, deg: f32) -> Vec2 {
    let (sn, cs) = deg.to_radians().sin_cos();
    let d = p - c;
    c + v2(d.x * cs - d.y * sn, d.x * sn + d.y * cs)
}

/// Champagne bob, head wings, mulberry skirt and a rose.
/// nod: Shadowverse (Vampy)
pub(crate) fn vamp_pip(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xF6D27A);
    let blouse = rgb(0xFFFFFF);
    let skirt = rgb(0x6D1F4F);
    let frill = rgb(0xFBCFE8);
    let red = rgb(0xF43F5E);
    let bone = rgb(0x9F1239);
    let rose = rgb(0xE11D48);
    let leaf = rgb(0x16A34A);
    let f = cx.f;
    let b = cx.back();
    sk.sil_ellipse(v2(b * 2.0, -22.0), 11.5, 12.5, 0.0, hair);
    body(sk, cx, blouse, blouse, rgb(0xF5F5F4));
    sk.detail(
        pts(&[(-8.9, -9.0), (8.9, -9.0), (9.0, -5.5), (-9.0, -5.5)]),
        skirt,
    );
    sk.detail(
        pts(&[(-10.0, -5.5), (10.0, -5.5), (10.0, -2.5), (-10.0, -2.5)]),
        skirt,
    );
    sk.line(pts(&[(-10.0, -2.7), (10.0, -2.7)]), 1.0, frill);
    for s in [-1.0f32, 1.0] {
        sk.sil_front(
            pts(&[(0.0, -17.5), (s * 4.0, -19.4), (s * 3.6, -15.6)]),
            red,
        );
    }
    sk.circle(v2(0.0, -17.5), 1.0, red);

    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[(s * 11.0, -29.0), (s * 16.0, -31.5), (s * 11.5, -25.0)]),
            pal::SKIN,
        );
    }
    let flap_deg = (cx.t * 8.0).sin() * 10.0 + if cx.rising { -10.0 } else { 0.0 };
    for s in [-1.0f32, 1.0] {
        let root = v2(s * 9.5, -35.5);
        let turn = flap_deg * s;
        let outer = spun(v2(s * 18.5, -49.0), root, turn);
        let mid = spun(v2(s * 20.5, -42.0), root, turn);
        let notch = spun(v2(s * 14.5, -38.5), root, turn);
        sk.sil(vec![root, outer, mid], red);
        sk.sil(vec![root, mid, notch], red);
        sk.line(pts(&[(root.x, root.y), (outer.x, outer.y)]), 1.0, bone);
    }

    head(sk, 12.0);
    let eyes = if cx.rising { Eyes::Smug } else { Eyes::Normal };
    face(sk, cx, eyes);
    let mx = 1.2 * f;
    sk.detail(
        pts(&[(mx + 0.8, -21.3), (mx + 2.0, -21.3), (mx + 1.4, -19.6)]),
        pal::WHITE,
    );
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 5, 2.6);
    side_locks(sk, hair, 9.0);
    let c = v2(f * 8.5, -37.5);
    sk.sil_front(oval(c, 2.4, 2.4, 0.0), rose);
    sk.ring(oval(c, 1.2, 1.2, 0.0), 0.8, bone);
    for s in [-1.0f32, 1.0] {
        sk.ellipse(c + v2(s * 2.4, 2.7), 1.8, 0.9, s * 22.0, leaf);
    }
}

/// Pearl hair with wheat tips, flat feather tufts, an ivory jacket and a beak wand.
/// nod: Arknights: Endfield (Perlica)
pub(crate) fn peli_can(sk: &mut Sketch, extra: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xF1F5F9);
    let wheat = rgb(0xE9C98B);
    let jacket = rgb(0xF8FAFC);
    let trim = rgb(0xFACC15);
    let slate = rgb(0x334155);
    let shaft = rgb(0x94A3B8);
    let spark = rgb(0xFDE047);
    let f = cx.f;
    let b = cx.back();
    let bx = b * 2.0;
    sk.sil_ellipse(v2(bx, -21.0), 11.5, 13.0, 0.0, hair);
    sk.detail(
        pts(&[
            (bx - 7.2, -11.0),
            (bx + 7.2, -11.0),
            (bx + 2.2, -8.3),
            (bx - 2.2, -8.3),
        ]),
        wheat,
    );

    body(sk, cx, slate, jacket, slate);
    for s in [-1.0f32, 1.0] {
        sk.detail(
            pts(&[
                (s * 7.4, -17.8),
                (s * 3.4, -17.8),
                (s * 3.8, -3.4),
                (s * 8.2, -3.4),
            ]),
            jacket,
        );
        sk.line(pts(&[(s * 3.4, -17.4), (s * 3.8, -3.6)]), 1.0, trim);
    }
    sk.detail(
        rounded_rect_pts(Rect::new(-4.5, -20.0, 9.0, 2.5), 0.6),
        slate,
    );

    let dance = if cx.rising { 0.0 } else { (cx.t * 3.9).sin() };
    let lift = (cx.t * TAU / 1.2).sin() * 6.0;
    for s in [-1.0f32, 1.0] {
        for (c, rx, ry, deg) in [
            (v2(dance + s * 14.0, -34.0), 6.0, 1.8, -s * (12.0 + lift)),
            (v2(dance + s * 13.5, -31.5), 5.0, 1.5, -s * (4.0 + lift)),
        ] {
            sk.sil_ellipse(c, rx, ry, deg, jacket);
            let (sn, cs) = deg.to_radians().sin_cos();
            sk.circle(c + v2(s * rx * cs, s * rx * sn), 1.0, trim);
        }
    }

    head(sk, 12.0);
    face(sk, cx, Eyes::Normal);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 4, 2.8);
    side_locks(sk, hair, 8.0);

    let h = hand(cx) + v2(dance, 0.0);
    sk.sil_line(pts(&[(h.x, h.y), (h.x + f * 1.5, h.y - 11.0)]), 1.2, shaft);
    sk.sil(
        pts(&[
            (h.x + f * 0.5, h.y - 11.0),
            (h.x + f * 5.5, h.y - 12.5),
            (h.x + f * 2.0, h.y - 13.5),
        ]),
        trim,
    );
    let glow = 0.4 + 0.6 * (0.5 + 0.5 * (cx.t * TAU / 0.5).sin());
    let sp = h + v2(f * 6.8, -13.2);
    extra.line(
        pts(&[
            (sp.x, sp.y - 2.2),
            (sp.x + f * 1.6, sp.y),
            (sp.x, sp.y + 2.2),
        ]),
        0.9,
        pal::with_alpha(spark, glow),
    );
}

/// Indigo twin tails, branched horns with red tips, a tufted sky-blue tail and a hip sword.
/// nod: Arknights: Endfield (Chen Qianyu)
pub(crate) fn chen_ching(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0x312E81);
    let dress = rgb(0xF8FAFC);
    let blue = rgb(0x2563EB);
    let boots = rgb(0x1F2937);
    let horn = rgb(0x475569);
    let tip = rgb(0xEF4444);
    let sky = rgb(0x38BDF8);
    let sheath = rgb(0x1F2937);
    let guard = rgb(0xFACC15);
    let f = cx.f;
    let b = cx.back();
    let swish = (cx.t * 3.0).sin() * 1.5;
    sk.sil_line(
        pts(&[
            (b * 7.0, -6.0),
            (b * 13.0, -3.0),
            (b * 17.0, -7.0),
            (b * 19.0, -12.0 + swish),
        ]),
        3.0,
        sky,
    );
    sk.sil_ellipse(v2(b * 19.5, -14.5 + swish), 2.0, 3.2, b * -15.0, tip);
    sk.sil_line(pts(&[(b * 3.0, -9.0), (b * 19.0, -12.0)]), 2.0, sheath);

    let swing = (cx.t * 2.6).sin() * 8.0;
    for s in [-1.0f32, 1.0] {
        sk.sil_ellipse(v2(s * 13.0, -22.0), 3.0, 8.5, s * -6.0 + swing, hair);
    }

    body(sk, cx, dress, blue, boots);
    for s in [-1.0f32, 1.0] {
        sk.detail(
            pts(&[
                (s * 7.6, -18.5),
                (s * 3.2, -18.5),
                (s * 3.6, -12.0),
                (s * 8.6, -12.0),
            ]),
            blue,
        );
    }
    sk.line(
        pts(&[(b * 3.0, -9.0), (b * 3.0 + f * 3.2, -7.6)]),
        1.3,
        sheath,
    );
    sk.detail(
        rounded_rect_pts(Rect::new(b * 3.0 - 0.6, -10.5, 1.2, 3.0), 0.3),
        guard,
    );
    let shake = if cx.rising {
        0.0
    } else {
        (cx.t * 16.0).sin() * 1.5
    };
    let h = hand(cx);
    sk.sil_circle(h + v2(shake, 0.2), 1.9, pal::SKIN);

    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[(s * 4.0, -38.5), (s * 7.5, -39.0), (s * 6.5, -49.0)]),
            horn,
        );
        sk.sil(
            pts(&[(s * 6.5, -43.0), (s * 7.2, -44.5), (s * 10.5, -46.0)]),
            horn,
        );
        sk.circle(v2(s * 6.5, -49.0), 0.9, tip);
        sk.circle(v2(s * 10.5, -46.0), 0.9, tip);
    }

    head(sk, 12.0);
    let eyes = if cx.rising { Eyes::Smug } else { Eyes::Normal };
    face(sk, cx, eyes);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 4, 2.8);
    for s in [-1.0f32, 1.0] {
        sk.circle(v2(s * 11.5, -31.0), 1.3, tip);
    }
}

/// Long magenta ponytails, headphones, a green checkered visor and white-and-cyan armor.
/// nod: DDR (Rinon)
pub(crate) fn visor_rin(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xEC2F7B);
    let armor = rgb(0xE0F2FE);
    let suit = rgb(0x1E1B2E);
    let cyan = rgb(0x22D3EE);
    let boots = rgb(0x67E8F9);
    let band = rgb(0x7C3AED);
    let cup = rgb(0xF1F5F9);
    let visor = rgb(0x4ADE80);
    let visor_dark = rgb(0x16A34A);
    let gum = rgb(0xF9A8D4);
    let f = cx.f;
    let b = cx.back();
    let sway = (cx.t * 3.2).sin() * 2.0;

    for (i, len) in [24.0f32, 19.0].into_iter().enumerate() {
        let i = i as f32;
        sk.sil(
            pts(&[
                (b * 7.0, -33.0 + i * 3.0),
                (b * 12.0, -30.0),
                (b * (16.0 + len * 0.45) + sway, -18.0 + len * 0.25 + i * 3.0),
                (b * 9.0, -20.0 + i * 4.0),
            ]),
            hair,
        );
    }

    body(sk, cx, suit, armor, boots);
    sk.detail(
        pts(&[(-7.0, -18.5), (7.0, -18.5), (8.4, -14.5), (-8.4, -14.5)]),
        armor,
    );
    sk.line(pts(&[(0.0, -18.0), (0.0, -3.5)]), 1.2, cyan);
    for s in [-1.0f32, 1.0] {
        sk.circle(v2(s * 6.0, -16.5), 1.0, cyan);
    }

    head(sk, 12.0);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 5, 2.6);
    side_locks(sk, hair, 9.0);

    let vy = -26.5;
    let vx = f * 1.2;
    sk.sil_front(
        rounded_rect_pts(Rect::new(vx - 10.0, vy - 3.4, 20.0, 6.8), 2.2),
        visor,
    );
    for i in 0..5 {
        for j in 0..2 {
            if (i + j) % 2 == 0 {
                sk.detail(
                    rounded_rect_pts(
                        Rect::new(
                            vx - 9.0 + i as f32 * 3.6,
                            vy - 2.6 + j as f32 * 2.6,
                            3.6,
                            2.6,
                        ),
                        0.2,
                    ),
                    visor_dark,
                );
            }
        }
    }
    let mouth = v2(f * 1.4, -20.8);
    let bubble = if cx.rising { 2.6 } else { 1.6 };
    sk.circle(mouth, bubble, gum);

    sk.line(
        pts(&[(-12.0, -33.0), (-9.0, -41.0), (9.0, -41.0), (12.0, -33.0)]),
        1.6,
        band,
    );
    for s in [-1.0f32, 1.0] {
        sk.sil_ellipse(v2(s * 12.4, -27.5), 2.8, 4.2, 0.0, cup);
        sk.ellipse(v2(s * 12.8, -27.5), 1.2, 2.6, 0.0, band);
    }
}

/// Pink high twin-tails with an ahoge, a fanged grin, a cropped black jacket and red greaves.
/// nod: TenSura (Milim)
pub(crate) fn mili_mu(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xF472B6);
    let jacket = rgb(0x1F1B24);
    let top = rgb(0xF8FAFC);
    let boots = rgb(0xDC2626);
    let stripe = rgb(0xFBCFE8);
    let gem = rgb(0x22C55E);
    let fang = rgb(0xFFFFFF);
    let f = cx.f;
    let b = cx.back();
    let sway = (cx.t * 3.4).sin() * 2.5;

    for s in [-1.0f32, 1.0] {
        sk.sil(
            pts(&[
                (s * 8.0, -37.0),
                (s * 13.0, -36.0),
                (s * 21.0 + sway * s, -22.0),
                (s * 18.0 + sway * s, -12.0),
                (s * 12.0, -24.0),
            ]),
            hair,
        );
        sk.circle(v2(s * 10.0, -36.5), 1.5, jacket);
    }

    body(sk, cx, jacket, jacket, boots);
    sk.detail(
        pts(&[(-6.5, -18.5), (6.5, -18.5), (7.4, -14.5), (-7.4, -14.5)]),
        top,
    );
    for i in 0..3 {
        let y = -11.0 + i as f32 * 2.6;
        sk.line(
            pts(&[(-5.0, y), (-1.0, y)]),
            1.2,
            if i % 2 == 0 { stripe } else { top },
        );
    }
    sk.circle(v2(b * 8.4, -17.0), 1.5, gem);

    head(sk, 12.0);
    let eyes = if cx.rising { Eyes::Smug } else { Eyes::Normal };
    face(sk, cx, eyes);
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 5, 2.8);
    side_locks(sk, hair, 8.0);
    sk.line(
        pts(&[
            (0.0, -40.5),
            (f * 2.0, -46.0),
            (f * 6.5, -48.0),
            (f * 8.0, -45.5),
        ]),
        1.0,
        hair,
    );
    for s in [-1.0f32, 1.0] {
        sk.detail(
            pts(&[
                (f * 1.4 + s * 1.6, -21.6),
                (f * 1.4 + s * 2.6, -21.6),
                (f * 1.4 + s * 2.1, -19.8),
            ]),
            fang,
        );
    }
}

/// Tall white rabbit ears (the front one folds), pale twin braids with carrot ties,
/// a fluffy white collar, a buck tooth and a carrot in hand.
/// nod: hololive (Usada Pekora)
pub(crate) fn usa_peko(sk: &mut Sketch, cx: &Ctx) {
    let hair = rgb(0xEFF6FF);
    let tips = rgb(0x93C5FD);
    let dress = rgb(0x1E3A8A);
    let fluff = rgb(0xFFFFFF);
    let boots = rgb(0x7DD3FC);
    let inner = rgb(0xBFDBFE);
    let carrot = rgb(0xF97316);
    let leaf = rgb(0x22C55E);
    let f = cx.f;
    let b = cx.back();
    let sway = (cx.t * 3.0).sin() * 1.2;

    sk.sil_circle(v2(b * 10.0, -6.0), 3.0, fluff);
    for s in [-1.0f32, 1.0] {
        let end = v2(s * 13.5 + sway, -12.0);
        sk.sil_line(
            pts(&[(s * 10.5, -31.0), (s * 13.0, -22.0), (end.x, end.y)]),
            3.6,
            hair,
        );
        sk.sil_ellipse(end + v2(0.0, 1.0), 2.0, 2.6, 0.0, tips);
        let tie = v2(s * 12.4, -19.5);
        sk.sil(
            pts(&[
                (tie.x - 1.8, tie.y),
                (tie.x + 1.8, tie.y),
                (tie.x, tie.y + 4.0),
            ]),
            carrot,
        );
        sk.ellipse(tie + v2(0.0, -1.0), 1.4, 0.8, 0.0, leaf);
    }

    body(sk, cx, dress, fluff, boots);
    sk.line(pts(&[(-9.6, -4.0), (9.6, -4.0)]), 1.2, fluff);
    for x in [-4.5f32, 0.0, 4.5] {
        sk.sil_circle(v2(x, -17.8), 2.8, fluff);
    }

    let twitch = (cx.t * 2.2).sin() * 1.0;
    for s in [-1.0f32, 1.0] {
        let tip = if s == f {
            [(s * 7.0, -50.0), (s * 11.5, -49.0)]
        } else {
            [(s * 6.8 + twitch, -53.0), (s * 7.2 + twitch, -56.0)]
        };
        let ear = [(s * 4.8, -37.0), (s * 6.0, -45.0), tip[0], tip[1]];
        sk.sil_line(pts(&ear), 5.0, hair);
        sk.line(pts(&ear[..3]), 1.8, inner);
    }

    head(sk, 12.0);
    let eyes = if cx.rising { Eyes::Smug } else { Eyes::Normal };
    face(sk, cx, eyes);
    sk.detail(
        rounded_rect_pts(Rect::new(f * 1.2 - 0.9, -21.0, 1.8, 1.7), 0.3),
        fluff,
    );
    hair_cap(sk, hair, 13.0);
    bangs(sk, hair, -11.0, 11.0, -32.5, 5, 2.6);
    side_locks(sk, hair, 7.0);

    let h = hand(cx);
    sk.sil(
        pts(&[
            (h.x - 1.6, h.y - 1.0),
            (h.x + 1.6, h.y - 1.0),
            (h.x + f * 1.0, h.y + 5.5),
        ]),
        carrot,
    );
    sk.ellipse(h + v2(0.0, -2.2), 1.4, 0.9, 0.0, leaf);
}
