//! Path trails: one ribbon drawn through the recorded points, oldest first. Unlike particle
//! trails they keep the shape of the jump arcs, and several of them live for seconds.

use macroquad::color::Color;
use macroquad::math::Vec2;

use super::LOGICAL_H;
use super::cosmetics::{TrailPoint, hash01, trail_spec};
use super::palette::{self as pal, rgb};
use super::shapes::{Mesh, star_pts, v2};

/// Neighbouring points further apart than this sit on both sides of a screen wrap.
const WRAP_DX: f32 = 200.0;
const CULL_MARGIN: f32 = 40.0;

/// Draw a path trail. `off` maps world to screen, `time` drives the animated ones.
/// Unknown ids draw `line`.
pub fn draw(trail_id: &str, pts: &[TrailPoint], off: Vec2, time: f32) {
    if pts.len() < 2 {
        return;
    }
    let mut m = Mesh::new();
    let p = Path { pts, off, time };
    match trail_id {
        "comet_tail" => p.comet(&mut m),
        "oscilloscope" => p.oscilloscope(&mut m),
        "constellation" => p.constellation(&mut m),
        "double_helix" => p.helix(&mut m),
        "calligraphy" => p.calligraphy(&mut m),
        "slime_trail" => p.slime(&mut m),
        "measuring_tape" => p.tape(&mut m),
        "neon_tube" => p.neon(&mut m),
        "phone_cord" => p.cord(&mut m),
        _ => p.line(&mut m),
    }
    m.draw();
}

/// Previews have no recorded history, so they fake one: an S-curve hanging `height` px
/// below `head`, sampled at the trail's real interval so time-keyed wiggles look right.
pub fn draw_demo(trail_id: &str, time: f32, head: Vec2, height: f32) {
    const N: usize = 40;
    let spec = trail_spec(trail_id);
    let mut pts = [TrailPoint::default(); N];
    let mut dist = 0.0;
    for i in 0..N {
        let from_head = N - 1 - i;
        let k = from_head as f32 / (N - 1) as f32;
        let pos = head + v2((k * 4.5 + time * 2.0).sin() * 7.0 * k, k * height);
        if i > 0 {
            dist += pos.distance(pts[i - 1].pos);
        }
        pts[i] = TrailPoint {
            pos,
            age: from_head as f32 * spec.interval,
            life: spec.life,
            seed: (i as u32 + 7).wrapping_mul(0x9E37_79B9),
            dist,
        };
    }
    draw(trail_id, &pts, Vec2::ZERO, time);
}

struct Path<'a> {
    pts: &'a [TrailPoint],
    off: Vec2,
    time: f32,
}

impl Path<'_> {
    fn at(&self, i: usize) -> Vec2 {
        self.pts[i].pos + self.off
    }

    fn spawned(&self, i: usize) -> f32 {
        self.time - self.pts[i].age
    }

    fn joined(&self, i: usize, j: usize) -> bool {
        (self.pts[i].pos.x - self.pts[j].pos.x).abs() < WRAP_DX
    }

    /// Indices `i` whose segment `i -> i + 1` is on screen and not across a wrap.
    fn segments(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.pts.len() - 1).filter(|&i| {
            let (a, b) = (self.at(i), self.at(i + 1));
            self.joined(i, i + 1)
                && a.y.max(b.y) > -CULL_MARGIN
                && a.y.min(b.y) < LOGICAL_H + CULL_MARGIN
        })
    }

    /// Unit normal of the path at point `i`, horizontal when the path has no direction.
    fn normal(&self, i: usize) -> Vec2 {
        let last = self.pts.len() - 1;
        let prev = if i > 0 && self.joined(i - 1, i) {
            i - 1
        } else {
            i
        };
        let next = if i < last && self.joined(i, i + 1) {
            i + 1
        } else {
            i
        };
        let d = self.pts[next].pos - self.pts[prev].pos;
        let len = d.length();
        if len < 1e-3 {
            return v2(1.0, 0.0);
        }
        v2(-d.y / len, d.x / len)
    }

    fn line(&self, m: &mut Mesh) {
        for i in self.segments() {
            let p = &self.pts[i];
            let c = rgb_wave(self.time * 1.2 - p.age * 0.6);
            m.segment(
                self.at(i),
                self.at(i + 1),
                1.5,
                pal::with_alpha(c, tail_fade(p.age01(), 0.2)),
            );
        }
    }

    fn comet(&self, m: &mut Mesh) {
        let width = |i: usize| 10.0 * (1.0 - self.pts[i].age01()).powf(1.3);
        for (color, alpha, scale) in [
            (rgb(0x38BDF8), 0.25, 1.8),
            (rgb(0x67E8F9), 0.75, 1.0),
            (pal::WHITE, 1.0, 0.4),
        ] {
            let c = pal::with_alpha(color, alpha);
            for i in self.segments() {
                let (wa, wb) = (width(i) * scale, width(i + 1) * scale);
                taper(m, self.at(i), self.at(i + 1), wa, wb, c);
                m.disc(self.at(i + 1), wb / 2.0, c);
            }
        }
    }

    fn oscilloscope(&self, m: &mut Mesh) {
        let trace = |i: usize| self.at(i) + self.normal(i) * (self.spawned(i) * 38.0).sin() * 5.0;
        for (color, alpha, w) in [(rgb(0x22C55E), 0.25, 5.0), (rgb(0x86EFAC), 1.0, 1.4)] {
            for i in self.segments() {
                let a = alpha * (1.0 - self.pts[i].age01()).powf(1.5);
                m.segment(trace(i), trace(i + 1), w, pal::with_alpha(color, a));
            }
        }
        let beam = self.pts.len() - 1;
        m.disc(trace(beam), 2.2, pal::with_alpha(rgb(0xDCFCE7), 0.9));
    }

    fn constellation(&self, m: &mut Mesh) {
        let is_star = |p: &TrailPoint| hash01(p.seed, 5) < 0.12;
        let on_screen = |v: Vec2| v.y > -CULL_MARGIN && v.y < LOGICAL_H + CULL_MARGIN;
        let mut prev: Option<(Vec2, f32)> = None;
        for (i, p) in self.pts.iter().enumerate() {
            if i > 0 && !self.joined(i - 1, i) {
                prev = None;
            }
            if !is_star(p) {
                continue;
            }
            let at = self.at(i);
            let fade = tail_fade(p.age01(), 0.3);
            if let Some((q, q_fade)) = prev
                && (on_screen(q) || on_screen(at))
            {
                let c = pal::with_alpha(rgb(0x818CF8), 0.7 * fade.min(q_fade));
                m.segment(q, at, 1.0, c);
            }
            prev = Some((at, fade));
        }
        for (i, p) in self.pts.iter().enumerate() {
            let at = self.at(i);
            if !is_star(p) || !on_screen(at) {
                continue;
            }
            let twinkle = 0.65 + 0.35 * (self.time * 5.0 + hash01(p.seed, 6) * 6.3).sin();
            let r = 3.8 * (p.age * 6.0).min(1.0) * (0.8 + 0.2 * twinkle);
            let fade = tail_fade(p.age01(), 0.3);
            let c = if hash01(p.seed, 7) < 0.5 {
                rgb(0xFACC15)
            } else {
                pal::WHITE
            };
            let star = star_pts(at, r, r * 0.4, 4, 0.0);
            m.stroke(&star, 1.0, pal::with_alpha(pal::INK, 0.45 * fade), true);
            m.fan(&star, pal::with_alpha(c, fade * twinkle.max(0.6)));
        }
    }

    fn helix(&self, m: &mut Mesh) {
        let phase = |i: usize| self.spawned(i) * 22.0 + self.time * 4.0;
        let strand =
            |i: usize, side: f32| self.at(i) + self.normal(i) * phase(i).sin() * 6.0 * side;
        let strands = [(1.0, rgb(0xF472B6)), (-1.0, rgb(0x22D3EE))];
        let draw_strands = |m: &mut Mesh, front: bool| {
            for (side, color) in strands {
                for i in self.segments() {
                    if (phase(i).cos() * side > 0.0) != front {
                        continue;
                    }
                    let life = 1.0 - self.pts[i].age01();
                    let (w, a) = if front {
                        (2.4, life)
                    } else {
                        (1.4, 0.5 * life)
                    };
                    m.segment(
                        strand(i, side),
                        strand(i + 1, side),
                        w,
                        pal::with_alpha(color, a),
                    );
                }
            }
        };
        draw_strands(m, false);
        for i in self.segments() {
            if (self.spawned(i) * 10.0).floor() == (self.spawned(i + 1) * 10.0).floor() {
                continue;
            }
            let a = 0.4 * (1.0 - self.pts[i + 1].age01());
            m.segment(
                strand(i + 1, 1.0),
                strand(i + 1, -1.0),
                1.0,
                pal::with_alpha(pal::INK, a),
            );
        }
        draw_strands(m, true);
    }

    /// Slow stretches (jump apexes) pool ink into fat strokes; fast ones thin out.
    fn calligraphy(&self, m: &mut Mesh) {
        let last = self.pts.len() - 1;
        let width = |i: usize| {
            let j = if i < last { i + 1 } else { i - 1 };
            let gap = self.pts[i].pos.distance(self.pts[j].pos);
            let dry = self.pts[i].age01();
            (7.0 - gap * 0.4).clamp(1.5, 6.0) * (1.0 - 0.3 * dry)
        };
        let ink = |i: usize| {
            let dry = self.pts[i].age01();
            pal::with_alpha(pal::lerp(pal::INK, rgb(0x64748B), dry), 1.0 - dry * dry)
        };
        for i in self.segments() {
            let c = ink(i);
            let (wa, wb) = (width(i), width(i + 1));
            taper(m, self.at(i), self.at(i + 1), wa, wb, c);
            m.disc(self.at(i + 1), wb / 2.0, c);
            let p = &self.pts[i];
            if hash01(p.seed, 6) < 0.05 {
                let spot = self.at(i) + self.normal(i) * (hash01(p.seed, 7) - 0.5) * 22.0;
                m.disc(spot, 0.8 + 1.4 * hash01(p.seed, 8), c);
            }
        }
    }

    fn slime(&self, m: &mut Mesh) {
        let fade = |i: usize| tail_fade(self.pts[i].age01(), 0.3);
        for i in self.segments() {
            let c = pal::with_alpha(rgb(0x65A30D), 0.9 * fade(i));
            m.segment(self.at(i), self.at(i + 1), 5.0, c);
            m.disc(self.at(i + 1), 2.5, c);
        }
        let shine = v2(-0.8, -0.8);
        for i in self.segments() {
            let c = pal::with_alpha(rgb(0xECFCCB), 0.8 * fade(i));
            m.segment(self.at(i) + shine, self.at(i + 1) + shine, 1.3, c);
        }
        for i in self.segments() {
            let p = &self.pts[i];
            if hash01(p.seed, 8) >= 0.08 {
                continue;
            }
            let grow = (p.age / 1.6).min(1.0);
            let len = 3.0 + 14.0 * grow * (2.0 - grow);
            let c = pal::with_alpha(rgb(0x84CC16), fade(i));
            let top = self.at(i);
            let tip = top + v2(0.0, len);
            taper(m, top, tip, 2.6, 1.0, c);
            m.disc(tip, 1.8, c);
        }
    }

    /// Ticks sit at fixed path distances, so they stay put as the tape unrolls.
    fn tape(&self, m: &mut Mesh) {
        const W: f32 = 7.0;
        const TICK: f32 = 8.0;
        let fade = |i: usize| tail_fade(self.pts[i].age01(), 0.2);
        for i in self.segments() {
            let c = pal::with_alpha(rgb(0xFACC15), fade(i));
            m.segment(self.at(i), self.at(i + 1), W, c);
            m.disc(self.at(i + 1), W / 2.0, c);
        }
        for i in self.segments() {
            let edge = pal::with_alpha(pal::INK, 0.5 * fade(i));
            let (na, nb) = (self.normal(i) * (W / 2.0), self.normal(i + 1) * (W / 2.0));
            let (a, b) = (self.at(i), self.at(i + 1));
            m.segment(a + na, b + nb, 0.8, edge);
            m.segment(a - na, b - nb, 0.8, edge);
            let (da, db) = (self.pts[i].dist, self.pts[i + 1].dist);
            if db <= da {
                continue;
            }
            let n = self.normal(i);
            let tick = pal::with_alpha(pal::INK, 0.8 * fade(i));
            let mut k = (da / TICK).floor() + 1.0;
            while k * TICK <= db {
                let at = a.lerp(b, (k * TICK - da) / (db - da)) - n * (W / 2.0);
                let len = if (k as i64) % 5 == 0 { 5.0 } else { 3.0 };
                m.segment(at, at + n * len, 0.9, tick);
                k += 1.0;
            }
        }
    }

    /// Whole-tube flicker, like a sign on a bad transformer.
    fn neon(&self, m: &mut Mesh) {
        let flicker = if hash01((self.time * 14.0) as u32, 9) < 0.07 {
            0.2
        } else {
            1.0
        };
        for (color, alpha, w) in [
            (rgb(0xEC4899), 0.18, 10.0),
            (rgb(0xF472B6), 0.9, 3.2),
            (rgb(0xFDF2F8), 1.0, 1.2),
        ] {
            for i in self.segments() {
                let a = alpha * flicker * (1.0 - self.pts[i].age01());
                let c = pal::with_alpha(color, a);
                m.segment(self.at(i), self.at(i + 1), w, c);
                if w > 3.0 {
                    m.disc(self.at(i + 1), w / 2.0, c);
                }
            }
        }
    }

    /// Loops back on itself wherever the player moves slower than the coil turns.
    fn cord(&self, m: &mut Mesh) {
        let coil = |i: usize| {
            let n = self.normal(i);
            let along = v2(n.y, -n.x);
            let ph = self.spawned(i) * 40.0;
            self.at(i) + along * ph.cos() * 6.0 + n * ph.sin() * 5.0
        };
        for i in self.segments() {
            let c = pal::with_alpha(rgb(0x334155), tail_fade(self.pts[i].age01(), 0.3));
            m.segment(coil(i), coil(i + 1), 1.8, c);
        }
    }
}

fn tail_fade(age01: f32, frac: f32) -> f32 {
    ((1.0 - age01) / frac).clamp(0.0, 1.0)
}

fn rgb_wave(x: f32) -> Color {
    const STOPS: [u32; 3] = [0xFF3355, 0x33EE66, 0x3388FF];
    let x = x.rem_euclid(3.0);
    let i = x as usize % 3;
    pal::lerp(rgb(STOPS[i]), rgb(STOPS[(i + 1) % 3]), x.fract())
}

/// Segment whose width goes from `wa` at `a` to `wb` at `b`.
fn taper(m: &mut Mesh, a: Vec2, b: Vec2, wa: f32, wb: f32, color: Color) {
    let d = b - a;
    let len = d.length();
    if len < 1e-4 {
        return;
    }
    let n = v2(-d.y / len, d.x / len);
    m.quad(
        a + n * (wa / 2.0),
        b + n * (wb / 2.0),
        b - n * (wb / 2.0),
        a - n * (wa / 2.0),
        color,
    );
}
