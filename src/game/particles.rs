//! Particles, jump trails and floating popups (DESIGN §6.3). Updates are pure; `draw` is not.

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::player::DT;
use crate::render::icons;
use crate::render::palette::{self as pal, rgb};
use crate::render::shapes::{Mesh, ellipse_pts, star_pts};
use crate::render::{self, Align, Fonts};

pub const CAP: usize = 180;
pub const TRAIL_LIFE: f32 = 0.40;
pub const TRAIL_INTERVAL: f32 = 0.045;
pub const POPUP_LIFE: f32 = 0.55;
pub const POPUP_RISE: f32 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Circle,
    Square,
    Diamond,
    Star,
    /// Expanding ring; `size` is the final radius.
    Ring,
    /// Speed line along the velocity.
    Streak,
    /// Tiny 3 x 2 px candy confetti.
    Confetti,
    /// Upright heart that pops in slightly larger than `size`, then settles.
    Heart,
}

#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub color: Color,
    pub shape: Shape,
    pub gravity: f32,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TrailBit {
    pub pos: Vec2,
    pub age: f32,
    pub seed: u32,
}

#[derive(Clone, Debug)]
pub struct Popup {
    pub pos: Vec2,
    pub text: String,
    pub color: Color,
    pub age: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Particles {
    pub items: Vec<Particle>,
    pub trail: Vec<TrailBit>,
    pub popups: Vec<Popup>,
}

impl Particles {
    pub fn count(&self) -> usize {
        self.items.len() + self.trail.len()
    }

    pub fn push(&mut self, p: Particle) {
        if self.count() < CAP {
            self.items.push(p);
        }
    }

    pub fn push_trail(&mut self, pos: Vec2, seed: u32) {
        if self.count() < CAP {
            self.trail.push(TrailBit {
                pos,
                age: 0.0,
                seed,
            });
        }
    }

    pub fn popup(&mut self, pos: Vec2, text: impl Into<String>, color: Color) {
        self.popups.push(Popup {
            pos,
            text: text.into(),
            color,
            age: 0.0,
        });
    }

    pub fn update(&mut self) {
        for p in &mut self.items {
            p.age += DT;
            p.vel.y += p.gravity * DT;
            p.pos += p.vel * DT;
        }
        self.items.retain(|p| p.age < p.life);
        for t in &mut self.trail {
            t.age += DT;
        }
        self.trail.retain(|t| t.age < TRAIL_LIFE);
        for p in &mut self.popups {
            p.age += DT;
        }
        self.popups.retain(|p| p.age < POPUP_LIFE);
    }

    /// Burst of `n` particles flying outward from `at`; `seed` varies the angles.
    #[allow(clippy::too_many_arguments)]
    pub fn burst(
        &mut self,
        at: Vec2,
        n: usize,
        speed: f32,
        size: f32,
        color: Color,
        shape: Shape,
        life: f32,
        seed: u32,
    ) {
        for i in 0..n {
            let a = (i as f32 + hash01(seed, i as u32) * 0.6) / n as f32 * std::f32::consts::TAU;
            let s = speed * (0.6 + 0.6 * hash01(seed, i as u32 + 77));
            self.push(Particle {
                pos: at,
                vel: Vec2::new(a.cos(), a.sin()) * s,
                age: 0.0,
                life,
                size,
                color,
                shape,
                gravity: 500.0,
                spin: hash01(seed, i as u32 + 5) * 360.0,
            });
        }
    }

    /// A used bunny spring popping into a puff of pink hearts that float up.
    pub fn heart_pop(&mut self, at: Vec2, seed: u32) {
        const COLORS: [Color; 3] = [pal::MONEY, rgb(0xF9A8D4), pal::DANGER];
        const N: usize = 9;
        for i in 0..N {
            let k = i as u32;
            let a = (i as f32 + hash01(seed, k) * 0.7) / N as f32 * std::f32::consts::TAU;
            let s = 90.0 + 110.0 * hash01(seed, k + 31);
            self.push(Particle {
                pos: at,
                vel: Vec2::new(a.cos(), a.sin() - 0.6) * s,
                age: 0.0,
                life: 0.7 + 0.3 * hash01(seed, k + 63),
                size: 9.0 + 6.0 * hash01(seed, k + 95),
                color: COLORS[i % COLORS.len()],
                shape: Shape::Heart,
                gravity: -140.0,
                spin: 0.0,
            });
        }
        self.ring(at, 26.0, pal::MONEY, 0.30);
    }

    /// 5 tiny particles puffing sideways from the feet on every bounce.
    pub fn jump_dust(&mut self, feet: Vec2, seed: u32) {
        for i in 0..5 {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let s = 60.0 + 70.0 * hash01(seed, i);
            self.push(Particle {
                pos: feet + Vec2::new(side * 6.0, -2.0),
                vel: Vec2::new(side * s, -20.0 - 30.0 * hash01(seed, i + 9)),
                age: 0.0,
                life: 0.30,
                size: 4.0,
                color: pal::with_alpha(rgb(0x94A3B8), 0.8),
                shape: Shape::Circle,
                gravity: 120.0,
                spin: 0.0,
            });
        }
    }

    pub fn ring(&mut self, at: Vec2, radius: f32, color: Color, life: f32) {
        self.push(Particle {
            pos: at,
            vel: Vec2::ZERO,
            age: 0.0,
            life,
            size: radius,
            color,
            shape: Shape::Ring,
            gravity: 0.0,
            spin: 0.0,
        });
    }

    pub fn streak(&mut self, at: Vec2, vel: Vec2, color: Color) {
        self.push(Particle {
            pos: at,
            vel,
            age: 0.0,
            life: 0.25,
            size: 14.0,
            color,
            shape: Shape::Streak,
            gravity: 0.0,
            spin: 0.0,
        });
    }

    /// Jump trail (drawn behind the player), world space shifted by `-cam_top`.
    pub fn draw_trail(&self, cam_top: f32, trail_id: &str) {
        let off = Vec2::new(0.0, -cam_top);
        for t in &self.trail {
            render::draw_trail_particle(trail_id, t.pos + off, t.age / TRAIL_LIFE, t.seed);
        }
    }

    /// Effect particles and popups, world space shifted by `-cam_top`.
    pub fn draw(&self, cam_top: f32, fonts: &Fonts) {
        let off = Vec2::new(0.0, -cam_top);
        let mut m = Mesh::new();
        for p in &self.items {
            draw_particle(&mut m, p, off);
        }
        m.draw();
        for p in &self.popups {
            let k = p.age / POPUP_LIFE;
            let pos = p.pos + off - Vec2::new(0.0, POPUP_RISE * k);
            let a = if k < 0.6 { 1.0 } else { 1.0 - (k - 0.6) / 0.4 };
            render::draw_text(
                &fonts.bold,
                &p.text,
                12.0,
                pos,
                pal::fade(p.color, a),
                Align::Center,
                Some((pal::with_alpha(pal::WHITE, 0.9 * a), 1.5)),
            );
        }
    }
}

fn draw_particle(m: &mut Mesh, p: &Particle, off: Vec2) {
    let k = (p.age / p.life).clamp(0.0, 1.0);
    let c = pal::fade(p.color, 1.0 - k);
    let pos = p.pos + off;
    let s = p.size;
    match p.shape {
        Shape::Circle => m.disc(pos, s / 2.0, c),
        Shape::Square => m.rect(Rect::new(pos.x - s / 2.0, pos.y - s / 2.0, s, s), c),
        Shape::Diamond => {
            let h = s / 2.0;
            let pts = [
                pos + Vec2::new(0.0, -h),
                pos + Vec2::new(h * 0.7, 0.0),
                pos + Vec2::new(0.0, h),
                pos + Vec2::new(-h * 0.7, 0.0),
            ];
            m.poly(&pts, c);
        }
        Shape::Star => {
            let rot = p.spin + k * 240.0;
            m.fan(&star_pts(pos, s / 2.0, s / 5.0, 4, rot), c);
        }
        Shape::Ring => {
            let r = 4.0 + (s - 4.0) * k;
            m.stroke(&ellipse_pts(pos, r, r, 0.0, 24), 2.0, c, true);
        }
        Shape::Streak => {
            let dir = p.vel.normalize_or_zero();
            m.segment(pos, pos - dir * s, 2.0, c);
        }
        Shape::Confetti => {
            let rot = (p.spin + k * 360.0).to_radians();
            let (sx, sy) = rot.sin_cos();
            let w = 1.5;
            let h = 1.0;
            m.quad(
                pos + Vec2::new(-w * sx - h * sy, -w * sy + h * sx),
                pos + Vec2::new(w * sx - h * sy, w * sy + h * sx),
                pos + Vec2::new(w * sx + h * sy, w * sy - h * sx),
                pos + Vec2::new(-w * sx + h * sy, -w * sy - h * sx),
                c,
            );
        }
        Shape::Heart => {
            let pop = 1.0 + 0.35 * (1.0 - (k * 6.0).min(1.0));
            m.poly(&icons::heart_points(pos, s / 2.0 * pop, 1.0), c);
        }
    }
}

pub fn hash01(seed: u32, k: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}
