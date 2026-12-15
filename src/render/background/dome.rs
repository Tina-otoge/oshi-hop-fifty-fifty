//! Dome Tour Finale (DESIGN-BACKGROUNDS §3.4): arena tier arcs, a penlight sea,
//! sweeping spotlights and encore confetti. Dark regime from 0 m.

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::super::palette as pal;
use super::super::shapes::{Mesh, v2};
use super::{BuildCtx, Colors, Drift, Recipe, Weights, hex};

pub const RECIPE: Recipe = Recipe {
    stops: [
        [0x17132B, 0x221C3A, 0xF9A8D4],
        [0x1D1430, 0x2A1D40, 0xFDBA74],
        [0x121029, 0x1D1A3A, 0xC4B5FD],
        [0x0D0B1F, 0x1A1530, 0xFDE68A],
    ],
    build,
    dynamic,
};

const TIER_STEP: f32 = 90.0;
const TILE: f32 = 900.0;

fn build(ctx: &mut BuildCtx) {
    let c = ctx.colors;
    // L1 arena tiers: shallow 1 px arcs every 90 px across the width (sagitta 30).
    let tier = pal::with_alpha(c.pattern, 0.8);
    // L2 static penlights on each arc; 48 of them sway dynamically (drawn below).
    let pen = pal::with_alpha(c.accent, 0.35);
    ctx.tile(TILE, 0.08, Drift::None, |m| {
        let mut y = 40.0;
        while y < TILE {
            let arc = super::arc(
                v2(240.0, y - 30.0),
                250.0,
                0.35,
                std::f32::consts::PI - 0.35,
                16,
            );
            m.stroke(&arc, 1.0, tier, false);
            y += TIER_STEP;
        }
    });
    ctx.tile(TILE, 0.25, Drift::None, |m| {
        let mut y = 40.0;
        while y < TILE {
            // Every 3rd slot stays empty: ~1 static penlight per 42 px per arc.
            let mut x = 14.0;
            let mut n = 0u32;
            while x < 466.0 {
                if n.is_multiple_of(3) {
                    m.rect(Rect::new(x, y + 4.0, 2.0, 5.0), pen);
                }
                x += 14.0;
                n += 1;
            }
            y += TIER_STEP;
        }
    });
}

fn dynamic(m: &mut Mesh, band: usize, c: Colors, w: Weights, _height: f32, _cam: f32, time: f32) {
    let _ = band;
    let pen = pal::with_alpha(c.accent, 0.55);
    // 48 swaying penlights across the visible arcs, phase x / 60.
    for i in 0..48u32 {
        let x = 10.0 + (i as f32 * 9.7) % 460.0;
        let y = 40.0 + (i as f32 * 13.0) % 780.0;
        let phase = x / 60.0;
        let sway = ((time * std::f32::consts::TAU * 1.1 + phase).sin()) * 0.35;
        let tip = v2(x + sway * 8.0, y);
        m.segment(v2(x, y + 5.0), tip, 2.0, pen);
    }
    // L3 spotlights from the top corners (0.06 white).
    let sweep = 0.15 * std::f32::consts::TAU * time;
    let sw = sweep.sin() * 0.31;
    let sc = pal::with_alpha(pal::WHITE, 0.06);
    for (ax, sy) in [(-20.0f32, 1.0f32), (500.0, -1.0)] {
        let base = v2(ax + 240.0 * sy, 58.0);
        let far = v2(240.0 + sw * 400.0 * sy, 900.0);
        let side = v2((far.x - base.x) * 0.05, 0.0);
        m.tri(
            base,
            far + side + v2(-20.0, 0.0),
            far - side + v2(20.0, 0.0),
            sc,
        );
    }
    // Band 3: 20 spinning confetti rects falling 40 px/s.
    let fw = w.at(2);
    if fw > 0.0 {
        let span = 900.0f32;
        for i in 0..20u32 {
            let x = super::hash(i * 5) * 460.0 + 10.0;
            let y = (super::hash(i * 7) * span - time * 40.0).rem_euclid(span);
            let spin = (time * 180.0 + i as f32 * 30.0).to_radians();
            let col = match i % 3 {
                0 => hex(0xFDE68A),
                1 => hex(0xF9A8D4),
                _ => pal::WHITE,
            };
            confetti(m, v2(x, y), spin, pal::with_alpha(col, 0.45 * fw));
        }
    }
}

fn confetti(m: &mut Mesh, c: Vec2, spin: f32, color: Color) {
    let (s, co) = spin.sin_cos();
    let (hw, hh) = (1.5, 2.5);
    let p = |x: f32, y: f32| v2(c.x + x * co - y * s, c.y + x * s + y * co);
    m.quad(p(-hw, -hh), p(hw, -hh), p(hw, hh), p(-hw, hh), color);
}
