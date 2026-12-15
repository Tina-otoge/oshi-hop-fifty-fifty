//! Final Chapter Panel (DESIGN-BACKGROUNDS §3.3): diagonal panel cuts, cached screentone
//! in the side panels, focus lines and sparkle / foil glints.

use macroquad::math::Rect;

use super::super::LOGICAL_W;
use super::super::palette as pal;
use super::super::shapes::{Mesh, v2};
use super::{BuildCtx, Colors, Drift, Recipe, Weights, hex};

pub const RECIPE: Recipe = Recipe {
    stops: [
        [0xF8F7F2, 0xE2E1DA, 0xC9C7BE],
        [0xF3E9D8, 0xE3D3BA, 0xC9B497],
        [0x17161C, 0x24232B, 0xFFFFFF],
        [0x1C1710, 0x2B2317, 0xE8C66A],
    ],
    build,
    dynamic,
};

const TILE: f32 = 800.0;
/// Screentone grid (the §8 q1 fallback: a coarse ~300-dot grid in the side panels).
const TONE_STEP: f32 = 40.0;

fn build(ctx: &mut BuildCtx) {
    let (c, band) = (ctx.colors, ctx.band);
    // L1 panel borders (vertical) + 2 diagonal cuts per tile.
    let border = pal::with_alpha(c.accent, 0.9);
    let cut = pal::with_alpha(c.accent, 0.35);
    let tone = pal::with_alpha(c.pattern, if band >= 2 { 0.9 } else { 0.6 });
    // L2 screentone dots on a 45 deg grid, fading out toward the center line.
    ctx.tile(TILE, 0.10, Drift::None, |m| {
        m.rect(Rect::new(8.0, 0.0, 3.0, TILE), border);
        m.rect(Rect::new(472.0, 0.0, 3.0, TILE), border);
        m.segment(
            v2(0.0, 90.0),
            v2(LOGICAL_W, 90.0 + LOGICAL_W * 0.28),
            3.0,
            cut,
        );
        m.segment(
            v2(0.0, 520.0),
            v2(LOGICAL_W, 520.0 - LOGICAL_W * 0.22),
            3.0,
            cut,
        );
        // Tone dots sit in the two side panels only (the §8 q1 fallback).
        let mut row = 0u32;
        let mut y = 0.0;
        while y < TILE {
            let mut x = if row.is_multiple_of(2) {
                0.0
            } else {
                TONE_STEP / 2.0
            };
            while x < 132.0 || (360.0..LOGICAL_W).contains(&x) {
                m.disc(v2(x, y), 1.4, tone);
                x += TONE_STEP;
                if (132.0..360.0).contains(&x) {
                    x = 360.0;
                }
            }
            y += TONE_STEP;
            row += 1;
        }
    });
}

fn dynamic(m: &mut Mesh, band: usize, _c: Colors, _w: Weights, _height: f32, _cam: f32, time: f32) {
    // L3 focus lines from the outer ring toward the center, re-rolled every 0.18 s.
    let col = if band >= 2 {
        pal::with_alpha(pal::WHITE, 0.10)
    } else {
        pal::with_alpha(hex(0x3A3946), 0.12)
    };
    let roll = (time / 0.18).floor() as u32;
    let target = v2(240.0, 400.0);
    for i in 0..28u32 {
        let a = i as f32 / 28.0 * std::f32::consts::TAU + 0.11;
        let edge = edge_point(a);
        let len = 40.0 + 45.0 * super::hash(i * 7 + roll.wrapping_mul(13));
        let inner = edge + (target - edge) * (len / (target - edge).length());
        let side = v2(-(target - edge).y, (target - edge).x) * 0.006;
        m.tri(edge + side, edge - side, inner, col);
    }
    // Sparkles (bands 0-1) or foil glints + one shimmer sweep (band 3).
    if band <= 1 {
        for i in 0..6u32 {
            let x = if i.is_multiple_of(2) {
                30.0
            } else {
                LOGICAL_W - 30.0
            };
            let y = 120.0 + i as f32 * 110.0;
            let a = 0.15 + 0.25 * (0.5 + 0.5 * (time + i as f32).sin());
            sparkle(m, v2(x, y), 5.0, pal::with_alpha(hex(0x8A8896), a));
        }
    }
    if band >= 3 {
        for i in 0..12u32 {
            let x = 28.0 + (i % 3) as f32 * 200.0;
            let y = 100.0 + (i / 3) as f32 * 200.0;
            let a = 0.45 * (0.5 + 0.5 * (time * 2.0 + i as f32).sin());
            sparkle(m, v2(x, y), 5.0, pal::with_alpha(hex(0xE8C66A), a));
        }
        let sweep = (time % 4.0) / 4.0;
        if sweep < 0.15 {
            let k = sweep / 0.15;
            let x = -120.0 + k * 720.0;
            m.segment(
                v2(x, 0.0),
                v2(x + 40.0, 800.0),
                2.0,
                pal::with_alpha(pal::WHITE, 0.12),
            );
        }
    }
}

fn edge_point(a: f32) -> macroquad::math::Vec2 {
    // Point on the screen border, so focus lines stay in the outer ring.
    let (dx, dy) = (a.cos(), a.sin());
    let (hw, hh) = (LOGICAL_W / 2.0 - 1.0, 400.0 - 1.0);
    let t = (hw / dx.abs().max(1e-4)).min(hh / dy.abs().max(1e-4));
    v2(240.0 + dx * t, 400.0 + dy * t)
}

fn sparkle(m: &mut Mesh, c: macroquad::math::Vec2, len: f32, color: macroquad::color::Color) {
    m.segment(
        v2(c.x - len, c.y - len),
        v2(c.x + len, c.y + len),
        1.0,
        color,
    );
    m.segment(
        v2(c.x - len, c.y + len),
        v2(c.x + len, c.y - len),
        1.0,
        color,
    );
}
