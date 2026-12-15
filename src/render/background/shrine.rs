//! Thousand-Step Shrine (DESIGN-BACKGROUNDS §3.1): mist bands, gutter banners and stone
//! lanterns, sakura branches, falling petals and fox-fire wisps.

use macroquad::math::Rect;

use super::super::palette as pal;
use super::super::shapes::{Mesh, v2};
use super::{BuildCtx, Colors, Drift, Recipe, Weights, hex, rrect};

pub const RECIPE: Recipe = Recipe {
    stops: [
        [0xF7F1EC, 0xECE3DC, 0xD9B8AE],
        [0xFCE5D3, 0xF3D2BA, 0xD9A38C],
        [0x1C1A2C, 0x27243B, 0xFCD9A8],
        [0x0F1F24, 0x173037, 0xA7F3D0],
    ],
    build,
    dynamic,
};

const TILE_MIST: f32 = 900.0;
const TILE_EDGE: f32 = 720.0;
const TILE_BRANCH: f32 = 900.0;

fn build(ctx: &mut BuildCtx) {
    let (c, band) = (ctx.colors, ctx.band);
    // L1 mist: three soft bands per 900 px tile.
    let mist = pal::with_alpha(c.pattern, 0.6);
    ctx.tile(TILE_MIST, 0.08, Drift::Slow, |m| {
        for i in 0..3 {
            let y = 140.0 + i as f32 * 300.0;
            rrect(
                m,
                Rect::new(60.0 + i as f32 * 40.0, y, 560.0, 44.0),
                22.0,
                mist,
            );
        }
    });
    // L2 shrine edges: nobori banners + stone lanterns in the gutters only.
    let banner = pal::with_alpha(c.accent, 0.55);
    let stone = pal::shade(c.pattern, -0.15);
    ctx.tile(TILE_EDGE, 0.30, Drift::None, |m| {
        for side in [0.0, 424.0] {
            for k in 0..2 {
                let x = side + 20.0 + k as f32 * 22.0;
                let y = 110.0 + k as f32 * 340.0;
                m.rect(Rect::new(x + 5.0, y - 14.0, 3.0, 86.0), stone);
                m.rect(Rect::new(x, y, 12.0, 72.0), banner);
            }
            let lx = side + 30.0;
            let ly = 420.0;
            m.rect(Rect::new(lx - 11.0, ly, 22.0, 10.0), stone);
            m.rect(Rect::new(lx - 7.0, ly + 10.0, 14.0, 16.0), stone);
            m.rect(Rect::new(lx - 13.0, ly + 26.0, 26.0, 6.0), stone);
        }
    });
    // L3 sakura branches entering from opposite edges.
    let bark = pal::shade(c.pattern, -0.25);
    let blossom = if band >= 2 {
        pal::with_alpha(hex(0x4A3B4E), 0.6)
    } else {
        pal::with_alpha(hex(0xF6D5DC), 0.6)
    };
    ctx.tile(TILE_BRANCH, 0.55, Drift::None, |m| {
        let left = [v2(0.0, 90.0), v2(34.0, 78.0), v2(66.0, 84.0)];
        let right = [v2(480.0, 330.0), v2(448.0, 318.0), v2(420.0, 324.0)];
        for branch in [left, right] {
            m.stroke(&branch, 3.0, bark, false);
            for (i, p) in branch.iter().enumerate() {
                let r = 4.0 + (i % 3) as f32;
                m.disc(v2(p.x, p.y - 3.0), r, blossom);
            }
        }
        for i in 0..3u32 {
            let p = left[2] + v2(4.0 + i as f32 * 5.0, -6.0 - i as f32 * 4.0);
            m.disc(p, 4.5, blossom);
        }
        for i in 0..3u32 {
            let p = right[2] + v2(-4.0 - i as f32 * 5.0, -6.0 - i as f32 * 4.0);
            m.disc(p, 4.5, blossom);
        }
    });
}

fn dynamic(m: &mut Mesh, band: usize, c: Colors, w: Weights, _height: f32, _cam: f32, time: f32) {
    let span = crate::render::LOGICAL_H + 200.0;
    // 14 falling petals.
    let petal = if band >= 2 {
        pal::with_alpha(hex(0xE9D5DA), 0.3)
    } else {
        pal::with_alpha(hex(0xFBE3EA), 0.5)
    };
    for i in 0..14u32 {
        let speed = 22.0 + super::hash(i * 7) * 12.0;
        let sway = (time * std::f32::consts::TAU * 0.4 + i as f32).sin() * 10.0;
        let x = super::hash(i * 3) * 480.0 + sway;
        let y = (super::hash(i * 5) * span - time * speed - 0.0).rem_euclid(span) - 100.0;
        super::diamond(m, v2(x, y), 2.0, 1.5, petal);
    }
    // Lantern windows flicker from band 2.
    let lw = w.at(1);
    if lw > 0.0 {
        for i in 0..4u32 {
            let side = if i.is_multiple_of(2) { 30.0 } else { 454.0 };
            let y = (i / 2) as f32 * 840.0 + 160.0;
            let a = 0.85 + 0.15 * (time * 7.0 + i as f32).sin() * (time * 3.1 + i as f32).sin();
            m.rect(
                Rect::new(side - 4.0, y, 8.0, 8.0),
                pal::with_alpha(c.accent, lw * a),
            );
        }
    }
    // Fox-fire wisps from band 3.
    let fw = w.at(2);
    if fw > 0.0 {
        for i in 0..6u32 {
            let phase = super::hash(i * 11) * span;
            let x = 60.0
                + super::hash(i * 13) * 360.0
                + (time * std::f32::consts::TAU * 0.7 + i as f32).sin() * 8.0;
            let y = (phase - time * 18.0).rem_euclid(span);
            let col = if i.is_multiple_of(2) {
                hex(0xA7F3D0)
            } else {
                hex(0xFDE68A)
            };
            m.disc(v2(x, y), 4.0, pal::with_alpha(col, 0.45 * fw));
            for (k, a) in [(3.0, 0.45), (2.0, 0.3), (1.5, 0.15)] {
                let t = v2(x, y + 5.0);
                m.disc(
                    v2(t.x, t.y + 5.0 * k / 3.0 - 4.0),
                    k,
                    pal::with_alpha(col, a * 0.45 * fw),
                );
            }
        }
    }
}
