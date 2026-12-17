//! Hall of Legends (DESIGN-BACKGROUNDS §3.7), the capstone reward for clearing every
//! milestone: a colonnade of arched windows and trophy niches under rising god-rays,
//! with a turning coronation sigil below the chat band that grows a ring per band,
//! constellations from band 2 and a crown, halo glow and shooting stars at band 3.
//! Light regime for bands 0-1, dark for 2-3.

use std::f32::consts::{PI, TAU};

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::super::palette as pal;
use super::super::shapes::{Mesh, arc_pts, star_pts, v2};
use super::{BuildCtx, Colors, Drift, Recipe, Weights, diamond, hash};

pub const RECIPE: Recipe = Recipe {
    stops: [
        [0xFBF4E4, 0xF2E6CB, 0xC9A04A],
        [0xFDEBD8, 0xF5DCC0, 0xD08E45],
        [0x141029, 0x1D1836, 0xFDE68A],
        [0x0B0816, 0x161127, 0xFFE9A8],
    ],
    build,
    dynamic,
};

const TILE_ARCH: f32 = 560.0;
const TILE_PILLAR: f32 = 640.0;
const TILE_TROPHY: f32 = 760.0;
const TILE_STARS: f32 = 900.0;

/// Center of the coronation sigil, screen-fixed under the chat band (rule 7).
const SIGIL: Vec2 = Vec2::new(240.0, 640.0);
/// Rays fan out from below the bottom edge.
const RAY_ORIGIN: Vec2 = Vec2::new(240.0, 1080.0);

fn is_dark(band: usize) -> bool {
    band >= 2
}

/// Rule 1.3.3 outline color: pattern darkened (light regime) or lightened (dark) 15%.
fn outline(c: Colors, band: usize) -> Color {
    pal::shade(c.pattern, if is_dark(band) { 0.15 } else { -0.15 })
}

fn build(ctx: &mut BuildCtx) {
    let (c, band) = (ctx.colors, ctx.band);
    let line = outline(c, band);
    // L1 arched hall windows, low contrast, three per tile.
    ctx.tile(TILE_ARCH, 0.06, Drift::None, |m| {
        for cx in [80.0, 240.0, 400.0] {
            let (top, r) = (150.0, 42.0);
            let mut arch = arc_pts(v2(cx, top), r, r, PI, TAU, 12);
            arch.push(v2(cx + r, top + 320.0));
            arch.push(v2(cx - r, top + 320.0));
            m.poly(&arch, c.pattern);
            m.stroke(&arch, 1.5, pal::with_alpha(line, 0.5), true);
            m.rect(
                Rect::new(cx - 0.75, top - r + 6.0, 1.5, 320.0 + r - 6.0),
                pal::with_alpha(line, 0.35),
            );
        }
    });
    // L2 colonnade: one fluted pillar per gutter, a capital every tile.
    ctx.tile(TILE_PILLAR, 0.22, Drift::None, |m| {
        for x in [6.0, 442.0] {
            m.rect(Rect::new(x, 0.0, 32.0, TILE_PILLAR), c.pattern);
            for k in 0..3 {
                let fx = x + 8.0 + k as f32 * 8.0;
                m.rect(
                    Rect::new(fx - 0.75, 0.0, 1.5, TILE_PILLAR),
                    pal::with_alpha(line, 0.6),
                );
            }
            m.rect(Rect::new(x - 3.0, 40.0, 38.0, 8.0), line);
            m.rect(Rect::new(x - 1.0, 48.0, 34.0, 4.0), c.pattern);
        }
    });
    // L3 trophy niches, alternating gutters, each in a laurel.
    let gold = pal::with_alpha(c.accent, if is_dark(band) { 0.4 } else { 0.55 });
    ctx.tile(TILE_TROPHY, 0.45, Drift::None, |m| {
        trophy(m, v2(22.0, 180.0), gold);
        trophy(m, v2(458.0, 560.0), gold);
    });
    // L4 constellations, fading in with band 2.
    let sw = ctx.w.at(1);
    if is_dark(band) && sw > 0.0 {
        let star = pal::with_alpha(c.accent, 0.45 * sw);
        let link = pal::with_alpha(c.accent, 0.16 * sw);
        ctx.tile(TILE_STARS, 0.12, Drift::None, |m| {
            for fig in 0..3u32 {
                let ox = 40.0 + hash(fig * 17 + 3) * 300.0;
                let oy = 60.0 + fig as f32 * 290.0;
                let mut prev: Option<Vec2> = None;
                for k in 0..6u32 {
                    let p = v2(
                        ox + hash(fig * 31 + k * 7) * 140.0,
                        oy + hash(fig * 29 + k * 5 + 1) * 160.0,
                    );
                    if let Some(q) = prev {
                        m.segment(q, p, 1.0, link);
                    }
                    let r = 2.0 + hash(fig * 13 + k) * 1.5;
                    m.fan(&star_pts(p, r, r * 0.35, 4, 0.0), star);
                    prev = Some(p);
                }
            }
        });
    }
}

/// A 22 px cup on a stem and base, wrapped in two laurel sprays.
fn trophy(m: &mut Mesh, c: Vec2, color: Color) {
    let mut cup = arc_pts(c, 11.0, 14.0, 0.0, PI, 10);
    cup.push(v2(c.x - 11.0, c.y));
    m.poly(&cup, color);
    for (side, a0) in [(-1.0f32, PI / 2.0), (1.0, -PI / 2.0)] {
        let handle = arc_pts(v2(c.x + side * 11.0, c.y + 5.0), 5.0, 5.0, a0, a0 + PI, 6);
        m.stroke(&handle, 2.0, color, false);
    }
    m.rect(Rect::new(c.x - 1.5, c.y + 14.0, 3.0, 8.0), color);
    m.rect(Rect::new(c.x - 8.0, c.y + 22.0, 16.0, 4.0), color);
    for side in [-1.0f32, 1.0] {
        for k in 0..5 {
            let a = PI / 2.0 + side * (0.5 + k as f32 * 0.42);
            let p = v2(c.x + a.cos() * 20.0, c.y + 8.0 + a.sin() * 20.0);
            diamond(m, p, 2.0, 3.5, color);
        }
    }
}

/// Arc from `a0` to `a1` in `n` bare segments (no per-frame allocation, unlike `stroke`).
fn ring(m: &mut Mesh, r: f32, (a0, a1, n): (f32, f32, u32), w: f32, color: Color) {
    let c = SIGIL;
    let at = |i: u32| {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        v2(c.x + a.cos() * r, c.y + a.sin() * r)
    };
    for i in 0..n {
        m.segment(at(i), at(i + 1), w, color);
    }
}

fn dynamic(m: &mut Mesh, band: usize, c: Colors, w: Weights, _height: f32, cam: f32, time: f32) {
    let dark = is_dark(band);
    let (w1, w2, w3) = (w.at(0), w.at(1), w.at(2));
    let glow = if dark {
        c.accent
    } else {
        pal::shade(c.accent, -0.1)
    };

    // God-rays: 16 thin wedges turning 0.25 deg/s (< 4 px/s in the chat band).
    let ray_col = if dark {
        pal::with_alpha(c.accent, 0.05)
    } else {
        pal::with_alpha(pal::WHITE, 0.32)
    };
    let step = PI / 16.0;
    let phase = (time * 0.25f32.to_radians()).rem_euclid(step);
    for i in 0..16u32 {
        let a = -PI + phase + i as f32 * step;
        let half = if i.is_multiple_of(2) { 0.035 } else { 0.02 };
        let breathe = 0.6 + 0.4 * (time * 0.5 + i as f32).sin();
        let far = |t: f32| RAY_ORIGIN + v2(t.cos(), t.sin()) * 1400.0;
        let mut col = ray_col;
        col.a *= breathe;
        m.tri(RAY_ORIGIN, far(a - half), far(a + half), col);
    }

    // Band 3 halo glow behind the sigil.
    if w3 > 0.0 {
        for (r, a) in [(170.0, 0.05), (120.0, 0.05), (70.0, 0.06)] {
            m.disc(SIGIL, r, pal::with_alpha(c.accent, a * w3));
        }
    }

    // The coronation sigil gains a layer per band.
    let sig = |a: f32| pal::with_alpha(glow, a);
    let spin = (time * 6.0).to_radians();
    ring(m, 150.0, (0.0, TAU, 48), 2.0, sig(0.24));
    for i in 0..12u32 {
        let a = spin + i as f32 / 12.0 * TAU;
        let p = SIGIL + v2(a.cos(), a.sin()) * 150.0;
        diamond(m, p, 3.0, 5.0, sig(0.3));
    }
    if w1 > 0.0 {
        let counter = -(time * 9.0).to_radians();
        for k in 0..4u32 {
            let a0 = counter + k as f32 * TAU / 4.0;
            ring(m, 122.0, (a0, a0 + PI / 3.0, 8), 1.5, sig(0.24 * w1));
        }
    }
    if w2 > 0.0 {
        let rot = (time * 3.0).to_radians();
        let pt = |i: u32| {
            let r = if i.is_multiple_of(2) { 108.0 } else { 70.0 };
            let a = rot + i as f32 / 16.0 * TAU - PI / 2.0;
            SIGIL + v2(a.cos(), a.sin()) * r
        };
        for i in 0..16u32 {
            m.segment(pt(i), pt(i + 1), 1.5, sig(0.22 * w2));
        }
    }
    if w3 > 0.0 {
        let crown = [
            v2(-34.0, 22.0),
            v2(-38.0, -18.0),
            v2(-18.0, 0.0),
            v2(0.0, -30.0),
            v2(18.0, 0.0),
            v2(38.0, -18.0),
            v2(34.0, 22.0),
        ];
        let col = sig(0.4 * w3);
        for (a, b) in crown.iter().zip(crown.iter().cycle().skip(1)) {
            m.segment(SIGIL + *a, SIGIL + *b, 2.0, col);
        }
        for tip in [crown[1], crown[3], crown[5]] {
            diamond(m, SIGIL + tip + v2(0.0, -6.0), 3.0, 4.0, col);
        }
        let orbit = (time * 20.0).to_radians();
        for i in 0..6u32 {
            let a = orbit + i as f32 / 6.0 * TAU;
            let p = SIGIL + v2(a.cos(), a.sin()) * 172.0;
            let tw = 0.5 + 0.5 * (time * 3.0 + i as f32).sin();
            let r = 2.0 + tw;
            fan_star(m, p, r, pal::with_alpha(c.accent, (0.3 + 0.3 * tw) * w3));
        }
    }

    // Rising golden motes, 3 px sway (< 6 px/s sideways in the chat band).
    let span = crate::render::LOGICAL_H + 200.0;
    let mote_a = if dark { 0.35 } else { 0.45 };
    for i in 0..18u32 {
        let speed = 18.0 + hash(i * 7 + 40) * 16.0;
        let x = hash(i * 3 + 41) * 480.0 + (time * TAU * 0.3 + i as f32).sin() * 3.0;
        let y = (hash(i * 5 + 42) * span - time * speed).rem_euclid(span) - 100.0;
        let tw = 0.6 + 0.4 * (time * 2.0 + i as f32).sin();
        diamond(m, v2(x, y), 1.5, 3.0, pal::with_alpha(glow, mote_a * tw));
    }

    // Band 2+: twinkling stars on a slow parallax.
    if w2 > 0.0 {
        for i in 0..12u32 {
            let sx = hash(i * 9 + 60) * 480.0;
            let sy = (hash(i * 9 + 61) * span - cam * 0.15).rem_euclid(span) - 100.0;
            let tw = 0.5 + 0.5 * (time * (1.5 + hash(i * 9 + 62) * 2.0) + i as f32).sin();
            let r = 1.5 + hash(i * 9 + 63) * 1.5;
            fan_star(
                m,
                v2(sx, sy),
                r,
                pal::with_alpha(pal::WHITE, 0.45 * tw * w2),
            );
        }
    }

    // Band 3: shooting stars, kept below the chat band since they move fast.
    if w3 > 0.0 {
        for i in 0..2u32 {
            let period = 3.5 + i as f32 * 1.3;
            let cycle = (time / period).floor() as u32;
            let t = time / period - cycle as f32;
            let life = 0.8 / period;
            if t > life {
                continue;
            }
            let k = t / life;
            let seed = cycle.wrapping_mul(31) + i * 7;
            let start = v2(200.0 + hash(seed) * 260.0, 430.0 + hash(seed + 1) * 160.0);
            let dir = v2(-0.8, 0.6);
            let head = start + dir * (k * 220.0);
            let tail = head - dir * 60.0;
            let n = v2(-dir.y, dir.x) * 1.0;
            let fade = (1.0 - k) * w3;
            m.tri(
                head + n,
                head - n,
                tail,
                pal::with_alpha(c.accent, 0.5 * fade),
            );
            m.disc(head, 1.5, pal::with_alpha(pal::WHITE, 0.7 * fade));
        }
    }
}

/// Small 4-point star without a heap allocation.
fn fan_star(m: &mut Mesh, c: Vec2, r: f32, color: Color) {
    let inner = r * 0.35;
    for i in 0..4 {
        let a = i as f32 * PI / 2.0 - PI / 2.0;
        let tip = c + v2(a.cos(), a.sin()) * r;
        let l = c + v2((a - PI / 4.0).cos(), (a - PI / 4.0).sin()) * inner;
        let rr = c + v2((a + PI / 4.0).cos(), (a + PI / 4.0).sin()) * inner;
        m.tri(l, tip, rr, color);
        m.tri(c, l, rr, color);
    }
}
