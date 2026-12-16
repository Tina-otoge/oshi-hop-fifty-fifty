//! Height ruler on the right edge (a tick every 100 m) and the rainbow line that cuts
//! across the screen at the big milestones, with a confetti burst when passed.

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::danmaku::MILESTONES;
use super::particles::{Particles, Shape, hash01};
use super::platforms::FLOOR_Y;
use super::{GameState, PX_PER_M};
use crate::render::palette::{self as pal, rgb};
use crate::render::shapes::Mesh;
use crate::render::{self, Align, Fonts};

const MINOR_EVERY_M: u32 = 5;
const SEGMENT_W: f32 = 12.0;
const CONFETTI_COUNT: u32 = 60;
const CONFETTI_COLORS: [u32; 6] = [0xFF2D55, 0xFF9F0A, 0xFACC15, 0x30D158, 0x0A84FF, 0xBF5AF2];

fn rainbow(x: f32) -> Color {
    let i = x.floor().rem_euclid(CONFETTI_COLORS.len() as f32) as usize;
    let next = CONFETTI_COLORS[(i + 1) % CONFETTI_COLORS.len()];
    pal::lerp(rgb(CONFETTI_COLORS[i]), rgb(next), x - x.floor())
}

fn is_milestone(m: u32) -> bool {
    MILESTONES.iter().any(|&(at, _)| at == m)
}

fn screen_y(g: &GameState, m: u32) -> f32 {
    FLOOR_Y - m as f32 * PX_PER_M - g.cam_top
}

pub fn draw(g: &GameState, fonts: &Fonts) {
    let h = render::LOGICAL_H;
    let lo = ((FLOOR_Y - g.cam_top - h) / PX_PER_M).floor().max(0.0) as u32;
    let hi = ((FLOOR_Y - g.cam_top) / PX_PER_M).ceil().max(0.0) as u32;
    let first = lo.div_ceil(MINOR_EVERY_M).max(1) * MINOR_EVERY_M;
    let mut ticks = Mesh::new();
    let mut labels = Vec::new();
    for m in (first..=hi).step_by(MINOR_EVERY_M as usize) {
        let (len, width, alpha, text) = if m % 100 == 0 {
            (26.0, 2.5, 0.8, Some(14.0))
        } else if m % 50 == 0 {
            (20.0, 2.0, 0.7, Some(12.0))
        } else if m % 25 == 0 {
            (15.0, 1.5, 0.55, Some(10.0))
        } else if m % 10 == 0 {
            (10.0, 1.5, 0.45, None)
        } else {
            (6.0, 1.0, 0.35, None)
        };
        let y = screen_y(g, m);
        ticks.segment(
            Vec2::new(render::LOGICAL_W - len, y),
            Vec2::new(render::LOGICAL_W, y),
            width,
            pal::with_alpha(pal::MUTED, alpha),
        );
        if let Some(size) = text {
            labels.push((m, size, len));
        }
    }
    ticks.draw();
    for (m, size, len) in labels {
        render::draw_text(
            &fonts.bold,
            &format!("{m}m"),
            size,
            Vec2::new(render::LOGICAL_W - len - 4.0, screen_y(g, m) + size * 0.35),
            pal::with_alpha(pal::MUTED, 0.9),
            Align::Right,
            None,
        );
    }
    for &(m, _) in &MILESTONES {
        if m >= lo && m <= hi {
            draw_milestone_line(g, fonts, m);
        }
    }
}

fn draw_milestone_line(g: &GameState, fonts: &Fonts, m: u32) {
    let y = screen_y(g, m);
    let passed = g.height_m() >= m;
    let alpha = if passed { 0.45 } else { 0.9 };
    let mut mesh = Mesh::new();
    let n = (render::LOGICAL_W / SEGMENT_W).ceil() as usize;
    for i in 0..n {
        let x = i as f32 * SEGMENT_W;
        let col = pal::with_alpha(rainbow(i as f32 * 0.18 + g.time * 1.5), alpha);
        mesh.rect(Rect::new(x, y - 2.0, SEGMENT_W, 4.0), col);
    }
    mesh.draw();
    let label = format!("{} M", super::hud::fmt_thousands(m));
    render::draw_text(
        &fonts.bold,
        &label,
        13.0,
        Vec2::new(8.0, y - 7.0),
        rainbow(g.time * 1.5),
        Align::Left,
        Some((pal::with_alpha(pal::WHITE, 0.9), 2.0)),
    );
}

/// Heights in `(prev, now]` that are big milestones.
pub fn crossed(prev: u32, now: u32) -> impl Iterator<Item = u32> {
    MILESTONES
        .iter()
        .map(|&(m, _)| m)
        .filter(move |&m| m > prev && m <= now)
}

pub fn confetti(particles: &mut Particles, m: u32, seed: u32) {
    debug_assert!(is_milestone(m));
    let y = FLOOR_Y - m as f32 * PX_PER_M;
    for i in 0..CONFETTI_COUNT {
        let r = |k: u32| hash01(seed.wrapping_add(i * 31), k);
        let shape = match i % 3 {
            0 => Shape::Square,
            1 => Shape::Diamond,
            _ => Shape::Confetti,
        };
        particles.push(super::particles::Particle {
            pos: Vec2::new(r(1) * render::LOGICAL_W, y),
            vel: Vec2::new((r(2) - 0.5) * 220.0, -(180.0 + r(3) * 360.0)),
            age: 0.0,
            life: 1.2 + r(4) * 0.8,
            size: if shape == Shape::Confetti {
                1.0
            } else {
                5.0 + r(5) * 2.0
            },
            color: rgb(CONFETTI_COLORS[(i as usize) % CONFETTI_COLORS.len()]),
            shape,
            gravity: 520.0,
            spin: r(6) * 360.0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossed_reports_each_milestone_once() {
        assert_eq!(crossed(0, 249).count(), 0);
        assert_eq!(crossed(249, 250).collect::<Vec<_>>(), [250]);
        assert_eq!(crossed(250, 1000).collect::<Vec<_>>(), [500, 1000]);
        assert_eq!(crossed(1000, 1000).count(), 0);
    }

    #[test]
    fn confetti_is_spawned_on_the_line() {
        let mut p = Particles::default();
        confetti(&mut p, 500, 7);
        assert!(!p.items.is_empty());
        let y = FLOOR_Y - 500.0 * PX_PER_M;
        assert!(p.items.iter().all(|i| i.pos.y == y));
    }
}
