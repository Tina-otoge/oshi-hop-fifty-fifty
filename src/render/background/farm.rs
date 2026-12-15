//! Rate-Up Server Farm (DESIGN-BACKGROUNDS §3.6): rack columns, drooping cables, blinking
//! LEDs on the side racks and the band-3 RNG core. Dark regime from 0 m.

use macroquad::color::Color;
use macroquad::math::Rect;

use super::super::palette as pal;
use super::super::shapes::{Mesh, v2};
use super::{BuildCtx, Colors, Drift, Recipe, Weights, hex};

pub const RECIPE: Recipe = Recipe {
    stops: [
        [0x10161D, 0x18212B, 0x86EFAC],
        [0x16130F, 0x221C15, 0xFDBA74],
        [0x120F22, 0x1D1834, 0xC4B5FD],
        [0x0C0A16, 0x17132A, 0xFDE68A],
    ],
    build,
    dynamic,
};

const TILE_RACK: f32 = 320.0;
const TILE_CABLE: f32 = 700.0;

fn build(ctx: &mut BuildCtx) {
    let c = ctx.colors;
    // L1 racks: three columns with 1 px slot lines every 10 px.
    let frame = c.pattern;
    let slot = pal::with_alpha(pal::shade(c.pattern, 0.15), 0.5);
    ctx.tile(TILE_RACK, 0.10, Drift::None, |m| {
        for (x, wide) in [(0.0, 70.0), (205.0, 70.0), (410.0, 70.0)] {
            m.rect(Rect::new(x, 0.0, wide, TILE_RACK), frame);
            let mut y = 4.0;
            while y < TILE_RACK {
                m.rect(Rect::new(x + 3.0, y, wide - 6.0, 1.0), slot);
                y += 10.0;
            }
        }
    });
    // L2 cables: 3 drooping 2 px polylines per 700 px tile in the gutters.
    let cable = pal::shade(c.pattern, 0.10);
    ctx.tile(TILE_CABLE, 0.30, Drift::None, |m| {
        for k in 0..3u32 {
            let x = 10.0 + k as f32 * 12.0;
            let y = 40.0 + k as f32 * 210.0;
            let mut pts = Vec::with_capacity(9);
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                pts.push(v2(
                    x + t * 30.0,
                    y + (t * std::f32::consts::PI).sin() * 26.0,
                ));
            }
            m.stroke(&pts, 2.0, cable, false);
        }
        for k in 0..3u32 {
            let x = 440.0 - k as f32 * 12.0;
            let y = 90.0 + k as f32 * 210.0;
            let mut pts = Vec::with_capacity(9);
            for i in 0..=8 {
                let t = i as f32 / 8.0;
                pts.push(v2(
                    x - t * 30.0,
                    y + (t * std::f32::consts::PI).sin() * 26.0,
                ));
            }
            m.stroke(&pts, 2.0, cable, false);
        }
    });
}

fn dynamic(m: &mut Mesh, band: usize, c: Colors, w: Weights, _height: f32, _cam: f32, time: f32) {
    let _ = band;
    // 36 LEDs on the side racks, toggling every 0.25 s.
    let step = (time / 0.25).floor() as u32;
    let leds: [Color; 2] = [c.accent, pal::shade(c.accent, 0.2)];
    for i in 0..36u32 {
        let on = super::hash(i + step.wrapping_mul(97)) < 0.3;
        if !on {
            continue;
        }
        let side = if i.is_multiple_of(2) { 12.0 } else { 440.0 };
        let x = side + (i % 3) as f32 * 14.0;
        let y = 24.0 + (i / 3) as f32 * 44.0;
        m.disc(v2(x, y), 1.5, pal::with_alpha(leds[(i % 2) as usize], 0.6));
    }
    // Band 3: the RNG core, two gold arcs r 120 at (240, 560).
    let fw = w.at(2);
    if fw > 0.0 {
        let a = (time * 12.0).to_radians();
        let col = pal::with_alpha(hex(0xFDE68A), 0.18 * fw);
        let core = v2(240.0, 560.0);
        let arc1 = super::arc(core, 120.0, a, a + 200.0f32.to_radians(), 10);
        m.stroke(&arc1, 3.0, col, false);
        let arc2 = super::arc(core, 120.0, -a, -a + 120.0f32.to_radians(), 8);
        m.stroke(&arc2, 3.0, col, false);
        for i in 0..8u32 {
            let t = a + i as f32 / 8.0 * std::f32::consts::TAU;
            let p = v2(core.x + t.cos() * 100.0, core.y + t.sin() * 100.0);
            let q = v2(core.x + t.cos() * 112.0, core.y + t.sin() * 112.0);
            m.segment(p, q, 2.0, col);
        }
    }
}
