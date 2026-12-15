//! City Pop Rooftop (DESIGN-BACKGROUNDS §3.2): a non-repeating start skyline, tower faces
//! in the gutters, a dusk sun / moon disc, lit windows and a flat cloud sea.

use macroquad::math::Rect;

use super::super::palette as pal;
use super::super::shapes::{Mesh, v2};
use super::{BuildCtx, Colors, Drift, Recipe, Weights, hex, rrect};

pub const RECIPE: Recipe = Recipe {
    stops: [
        [0xF3EFEA, 0xE4DDD6, 0xCFC6BE],
        [0xFDE6D8, 0xF0CBB8, 0xFDD9BF],
        [0x1B1830, 0x241F3D, 0xFDE68A],
        [0x0E1226, 0x1A2140, 0xEDE9F6],
    ],
    build,
    dynamic,
};

const TILE_TOWER: f32 = 256.0;

fn build(ctx: &mut BuildCtx) {
    let (c, band) = (ctx.colors, ctx.band);
    let w = ctx.w;
    // L2 start skyline: anchored to the run-start camera, sliding away as you climb.
    let anchor = ctx.anchor;
    let tower = pal::with_alpha(c.pattern, 1.0);
    let window = pal::with_alpha(c.accent, 0.25);
    ctx.anchor(0.12, |m| {
        let mut x = -10.0;
        let widths = [70.0, 52.0, 88.0, 46.0, 80.0, 56.0, 64.0, 92.0, 48.0];
        let heights = [
            230.0, 340.0, 190.0, 300.0, 410.0, 260.0, 360.0, 210.0, 320.0,
        ];
        for i in 0..9usize {
            let w = widths[i];
            let h = heights[i];
            let bottom = 800.0 + anchor;
            m.rect(Rect::new(x, bottom - h, w, h), tower);
            // Sparse windows keep the cached layer small (a few per building).
            for k in 0..4u32 {
                let wx = x + 8.0 + (k % 3) as f32 * 16.0;
                let wy = bottom - h + 16.0 + (k / 3) as f32 * 22.0;
                if wx < x + w - 12.0 {
                    m.rect(Rect::new(wx, wy, 5.0, 7.0), window);
                }
            }
            x += w + 4.0;
        }
    });
    // L3 tower faces: repeating window grid in the gutters only.
    let face = pal::with_alpha(c.pattern, 0.55);
    let lit_primary = pal::with_alpha(hex(0xFDE68A), 0.5);
    let lit_alt = pal::with_alpha(hex(0xF9A8D4), 0.5);
    let fade = 1.0 - w.at(2);
    ctx.tile(TILE_TOWER, 0.30, Drift::None, |m| {
        for (side, wide) in [(0.0, 54.0), (426.0, 54.0)] {
            m.rect(Rect::new(side, 0.0, wide, TILE_TOWER), face);
            let mut y = 6.0;
            while y < TILE_TOWER {
                let mut x = side + 6.0;
                let mut idx = (side as u32) * 977 + y as u32;
                while x < side + wide - 6.0 {
                    let lit = band >= 2 && super::hash(idx) < 0.3;
                    let col = if lit {
                        let base = if idx.is_multiple_of(2) {
                            lit_primary
                        } else {
                            lit_alt
                        };
                        pal::fade(base, 0.5 * fade)
                    } else {
                        pal::with_alpha(c.accent, 0.05 * fade)
                    };
                    m.rect(Rect::new(x, y, 6.0, 8.0), col);
                    x += 16.0;
                    idx = idx.wrapping_add(31);
                }
                y += 16.0;
            }
        }
    });
}

fn dynamic(m: &mut Mesh, band: usize, c: Colors, w: Weights, _height: f32, cam: f32, time: f32) {
    // L1 sun / moon disc, screen-fixed, below the chat band (rule 7).
    if band == 1 || (band == 0 && w.at(0) > 0.5) {
        let sun = c.accent;
        m.disc(v2(300.0, 560.0), 90.0, sun);
        for (dy, h) in [(20.0, 3.0), (38.0, 4.0), (54.0, 5.0), (68.0, 6.0)] {
            m.rect(Rect::new(210.0, 560.0 + dy, 180.0, h), c.base);
        }
    }
    let nw = w.at(1);
    if nw > 0.0 {
        m.disc(
            v2(380.0, 470.0),
            34.0,
            pal::with_alpha(hex(0xEDE9F6), 0.8 * nw),
        );
    }
    // Band 2: 3 windows toggle lit/unlit every 2 s, 2 tower-top beacons blink.
    if band >= 2 {
        for i in 0..3u32 {
            let lit = ((time / 2.0).floor() as u32 + i).is_multiple_of(2);
            if lit {
                let x = if i.is_multiple_of(2) { 20.0 } else { 452.0 };
                let y = 90.0 + i as f32 * 70.0;
                let col = if i.is_multiple_of(2) {
                    hex(0xFDE68A)
                } else {
                    hex(0xF9A8D4)
                };
                m.rect(Rect::new(x, y, 6.0, 8.0), pal::with_alpha(col, 0.5));
            }
        }
        let blink = 0.5 + 0.5 * (time * std::f32::consts::TAU * 0.5).sin();
        for x in [30.0, 462.0] {
            m.disc(
                v2(x, 300.0),
                2.5,
                pal::with_alpha(hex(0xFDBA74), 0.35 * blink),
            );
        }
    }
    // Band 3: twinkling night dots (same recipe as Night Stream) + flat cloud sea.
    let cw = w.at(2);
    if cw > 0.0 {
        let span = crate::render::LOGICAL_H + 200.0;
        for i in 0..24u32 {
            let sx = super::hash(i * 3) * 480.0;
            let sy = (super::hash(i * 3 + 1) * span - time * 8.0).rem_euclid(span) - 100.0;
            let tw = 0.5 + 0.5 * (time * (1.5 + super::hash(i * 3 + 2) * 2.5) + i as f32).sin();
            let r = 1.0 + super::hash(i * 7) * 1.2;
            m.disc(
                v2(sx, sy),
                r,
                pal::with_alpha(pal::WHITE, cw * (0.35 + 0.65 * tw)),
            );
        }
        for i in 0..3u32 {
            let y = (700.0 + i as f32 * 32.0 - cam * 0.05).rem_euclid(160.0) + 630.0;
            rrect(
                m,
                Rect::new(-20.0 + i as f32 * 60.0, y, 420.0, 22.0),
                11.0,
                pal::with_alpha(c.pattern, 0.5 * cw),
            );
        }
    }
}
