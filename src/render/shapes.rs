//! Triangle-mesh drawing core plus UI shape helpers (rounded rects, panels, pills).
//! Shapes are batched into one vertex list and flushed with `draw_mesh` in chunks that
//! fit macroquad's per-draw-call limits.

use std::f32::consts::TAU;

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};
use macroquad::models::{Mesh as MqMesh, Vertex, draw_mesh};

use super::palette;

/// Max vertices per `draw_mesh` call (default index capacity is 5000).
const CHUNK: usize = 4998;

pub const fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn seg_count(r: f32) -> usize {
    ((r * 1.3) as usize).clamp(10, 48)
}

/// Points of an ellipse (optionally rotated, degrees) - convex.
pub fn ellipse_pts(c: Vec2, rx: f32, ry: f32, rot_deg: f32, n: usize) -> Vec<Vec2> {
    let (s, co) = rot_deg.to_radians().sin_cos();
    (0..n)
        .map(|i| {
            let a = i as f32 / n as f32 * TAU;
            let (x, y) = (a.cos() * rx, a.sin() * ry);
            v2(c.x + x * co - y * s, c.y + x * s + y * co)
        })
        .collect()
}

/// Points along an elliptical arc from `a0` to `a1` (radians; y down, so -PI/2 is up).
pub fn arc_pts(c: Vec2, rx: f32, ry: f32, a0: f32, a1: f32, n: usize) -> Vec<Vec2> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            v2(c.x + a.cos() * rx, c.y + a.sin() * ry)
        })
        .collect()
}

pub fn rounded_rect_pts(r: Rect, radius: f32) -> Vec<Vec2> {
    let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    rounded_rect_pts_n(r, rad, (rad as usize / 2).clamp(3, 10))
}

fn rounded_rect_pts_n(r: Rect, radius: f32, n: usize) -> Vec<Vec2> {
    let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let corners = [
        (r.x + r.w - rad, r.y + rad, -0.25),
        (r.x + r.w - rad, r.y + r.h - rad, 0.0),
        (r.x + rad, r.y + r.h - rad, 0.25),
        (r.x + rad, r.y + rad, 0.5),
    ];
    let mut pts = Vec::with_capacity(4 * (n + 1));
    for (cx, cy, start) in corners {
        for i in 0..=n {
            let a = (start + 0.25 * i as f32 / n as f32) * TAU;
            pts.push(v2(cx + a.cos() * rad, cy + a.sin() * rad));
        }
    }
    pts
}

/// Star polygon (star-shaped, fill with `Mesh::fan`).
pub fn star_pts(c: Vec2, r_out: f32, r_in: f32, points: usize, rot_deg: f32) -> Vec<Vec2> {
    let base = rot_deg.to_radians() - TAU / 4.0;
    (0..points * 2)
        .map(|i| {
            let r = if i.is_multiple_of(2) { r_out } else { r_in };
            let a = base + i as f32 / (points * 2) as f32 * TAU;
            v2(c.x + a.cos() * r, c.y + a.sin() * r)
        })
        .collect()
}

/// 2D affine transform `p' = [a b; c d] p + t`, used to place/squash sketches on the CPU.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub m: [f32; 4],
    pub t: Vec2,
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        m: [1.0, 0.0, 0.0, 1.0],
        t: Vec2::ZERO,
    };

    pub fn apply(&self, p: Vec2) -> Vec2 {
        v2(
            self.m[0] * p.x + self.m[1] * p.y + self.t.x,
            self.m[2] * p.x + self.m[3] * p.y + self.t.y,
        )
    }

    /// `self` after `other` (apply `other` first).
    pub fn then(&self, other: &Affine) -> Affine {
        let [a, b, c, d] = self.m;
        let [e, f, g, h] = other.m;
        Affine {
            m: [a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h],
            t: self.apply(other.t),
        }
    }

    pub fn translate(x: f32, y: f32) -> Affine {
        Affine {
            m: [1.0, 0.0, 0.0, 1.0],
            t: v2(x, y),
        }
    }

    pub fn scale(sx: f32, sy: f32) -> Affine {
        Affine {
            m: [sx, 0.0, 0.0, sy],
            t: Vec2::ZERO,
        }
    }

    /// Rotation by `deg` degrees around `center`.
    pub fn rotate_about(deg: f32, center: Vec2) -> Affine {
        let (s, c) = deg.to_radians().sin_cos();
        let r = Affine {
            m: [c, -s, s, c],
            t: Vec2::ZERO,
        };
        Affine::translate(center.x, center.y)
            .then(&r)
            .then(&Affine::translate(-center.x, -center.y))
    }
}

/// Non-indexed triangle list.
#[derive(Default, Clone)]
pub struct Mesh {
    pub verts: Vec<(Vec2, Color)>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.verts.clear();
    }

    pub fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, color: Color) {
        self.verts.extend([(a, color), (b, color), (c, color)]);
    }

    pub fn quad(&mut self, a: Vec2, b: Vec2, c: Vec2, d: Vec2, color: Color) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }

    /// Fill a convex polygon (fan from the first vertex).
    pub fn poly(&mut self, pts: &[Vec2], color: Color) {
        if let Some((first, rest)) = pts.split_first() {
            for w in rest.windows(2) {
                self.tri(*first, w[0], w[1], color);
            }
        }
    }

    /// Fill a star-shaped polygon by fanning from its vertex centroid.
    pub fn fan(&mut self, pts: &[Vec2], color: Color) {
        if pts.len() < 3 {
            return;
        }
        let c = pts.iter().fold(Vec2::ZERO, |acc, p| acc + *p) / pts.len() as f32;
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            self.tri(c, *a, *b, color);
        }
    }

    pub fn rect(&mut self, r: Rect, color: Color) {
        let (l, t, rr, b) = (r.x, r.y, r.x + r.w, r.y + r.h);
        self.quad(v2(l, t), v2(rr, t), v2(rr, b), v2(l, b), color);
    }

    pub fn disc(&mut self, c: Vec2, r: f32, color: Color) {
        self.ellipse(c, r, r, color);
    }

    pub fn ellipse(&mut self, c: Vec2, rx: f32, ry: f32, color: Color) {
        let pts = ellipse_pts(c, rx, ry, 0.0, seg_count(rx.max(ry)));
        self.poly(&pts, color);
    }

    /// Thick segment without caps.
    pub fn segment(&mut self, a: Vec2, b: Vec2, w: f32, color: Color) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        let n = v2(-d.y / len, d.x / len) * (w / 2.0);
        self.quad(a + n, b + n, b - n, a - n, color);
    }

    /// Thick polyline with round joins and caps.
    pub fn stroke(&mut self, pts: &[Vec2], w: f32, color: Color, closed: bool) {
        let n = pts.len();
        if n == 0 {
            return;
        }
        let segs = if closed { n } else { n - 1 };
        for (a, b) in pts.iter().zip(pts.iter().cycle().skip(1)).take(segs) {
            self.segment(*a, *b, w, color);
        }
        let jr = w / 2.0;
        for p in pts {
            self.poly(&ellipse_pts(*p, jr, jr, 0.0, 8), color);
        }
    }

    /// Transform every vertex in place.
    pub fn transform(&mut self, xf: &Affine) {
        for (p, _) in &mut self.verts {
            *p = xf.apply(*p);
        }
    }

    pub fn draw(&self) {
        for chunk in self.verts.chunks(CHUNK) {
            let mesh = MqMesh {
                vertices: chunk
                    .iter()
                    .map(|(p, c)| Vertex::new(p.x, p.y, 0.0, 0.0, 0.0, *c))
                    .collect(),
                indices: (0..chunk.len() as u16).collect(),
                texture: None,
            };
            draw_mesh(&mesh);
        }
    }
}

/// Rounded rectangle with an optional border drawn fully inside `rect`.
/// Band between two closed outlines with matching point counts.
fn ring(m: &mut Mesh, outer: &[Vec2], inner: &[Vec2], color: Color) {
    let n = outer.len().min(inner.len());
    for i in 0..n {
        let j = (i + 1) % n;
        m.tri(outer[i], outer[j], inner[i], color);
        m.tri(inner[i], outer[j], inner[j], color);
    }
}

pub fn rounded_rect(rect: Rect, radius: f32, fill: Color, outline: Option<(Color, f32)>) {
    let mut m = Mesh::new();
    match outline {
        // A translucent fill would show the outline underlay through it: draw a real ring.
        Some((oc, t)) if t > 0.0 && fill.a < 1.0 => {
            let rad = radius.min(rect.w / 2.0).min(rect.h / 2.0).max(0.0);
            let n = (rad as usize / 2).clamp(3, 10);
            let inner = Rect::new(rect.x + t, rect.y + t, rect.w - 2.0 * t, rect.h - 2.0 * t);
            let inner_pts = rounded_rect_pts_n(inner, (rad - t).max(0.0), n);
            if fill.a > 0.0 {
                m.poly(&inner_pts, fill);
            }
            ring(&mut m, &rounded_rect_pts_n(rect, rad, n), &inner_pts, oc);
        }
        Some((oc, t)) if t > 0.0 => {
            m.poly(&rounded_rect_pts(rect, radius), oc);
            let inner = Rect::new(rect.x + t, rect.y + t, rect.w - 2.0 * t, rect.h - 2.0 * t);
            m.poly(&rounded_rect_pts(inner, (radius - t).max(0.0)), fill);
        }
        _ => m.poly(&rounded_rect_pts(rect, radius), fill),
    }
    m.draw();
}

pub fn fill_rounded_rect(rect: Rect, radius: f32, fill: Color) {
    rounded_rect(rect, radius, fill, None);
}

/// UI card (DESIGN §6.1): white fill, 2 px ink border, 4 px `#CBD5E1` drop shadow.
pub fn panel(rect: Rect) {
    panel_colored(rect, palette::CARD, palette::INK);
}

pub fn panel_colored(rect: Rect, fill: Color, border: Color) {
    let shadow = Rect::new(rect.x + 4.0, rect.y + 4.0, rect.w, rect.h);
    let shadow_col = palette::with_alpha(palette::CARD_SHADOW, fill.a.min(border.a));
    fill_rounded_rect(shadow, 10.0, shadow_col);
    rounded_rect(rect, 10.0, fill, Some((border, 2.0)));
}

/// Fully rounded capsule (radius = half height).
pub fn pill(rect: Rect, fill: Color, outline: Option<(Color, f32)>) {
    rounded_rect(rect, rect.h / 2.0, fill, outline);
}

pub fn circle(c: Vec2, r: f32, fill: Color, outline: Option<(Color, f32)>) {
    let mut m = Mesh::new();
    match outline {
        Some((oc, t)) if t > 0.0 && fill.a < 1.0 => {
            let n = seg_count(r);
            let inner = ellipse_pts(c, (r - t).max(0.0), (r - t).max(0.0), 0.0, n);
            if fill.a > 0.0 {
                m.poly(&inner, fill);
            }
            ring(&mut m, &ellipse_pts(c, r, r, 0.0, n), &inner, oc);
        }
        Some((oc, t)) if t > 0.0 => {
            m.disc(c, r, oc);
            m.disc(c, (r - t).max(0.0), fill);
        }
        _ => m.disc(c, r, fill),
    }
    m.draw();
}

/// Line with round caps.
pub fn line(a: Vec2, b: Vec2, w: f32, color: Color) {
    let mut m = Mesh::new();
    m.stroke(&[a, b], w, color, false);
    m.draw();
}

pub fn fill_rect(rect: Rect, color: Color) {
    let mut m = Mesh::new();
    m.rect(rect, color);
    m.draw();
}

/// Filled convex polygon with an optional centered outline.
pub fn polygon(pts: &[Vec2], fill: Color, outline: Option<(Color, f32)>) {
    let mut m = Mesh::new();
    m.poly(pts, fill);
    if let Some((oc, t)) = outline {
        m.stroke(pts, t, oc, true);
    }
    m.draw();
}

/// Pity Shard style diamond (DESIGN §2.4): pink outer, gold inner facet, white glint.
pub fn shard_icon(c: Vec2, size: f32) {
    let h = size / 2.0;
    let outer = [
        v2(c.x, c.y - h),
        v2(c.x + h, c.y),
        v2(c.x, c.y + h),
        v2(c.x - h, c.y),
    ];
    polygon(&outer, palette::SHARD, Some((palette::INK, 1.5)));
    let q = h * 0.45;
    let inner = [
        v2(c.x, c.y - q),
        v2(c.x + q, c.y),
        v2(c.x, c.y + q),
        v2(c.x - q, c.y),
    ];
    polygon(&inner, palette::rgb(0xFDE047), None);
    circle(
        v2(c.x - h * 0.3, c.y - h * 0.3),
        size * 0.07,
        palette::WHITE,
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_rect_stays_inside_bounds() {
        let r = Rect::new(10.0, 20.0, 100.0, 40.0);
        for p in rounded_rect_pts(r, 12.0) {
            assert!(p.x >= 9.99 && p.x <= 110.01 && p.y >= 19.99 && p.y <= 60.01);
        }
    }

    #[test]
    fn affine_composes_in_order() {
        let xf = Affine::translate(10.0, 0.0).then(&Affine::scale(2.0, 3.0));
        assert_eq!(xf.apply(v2(1.0, 1.0)), v2(12.0, 3.0));
        let r = Affine::rotate_about(90.0, v2(1.0, 0.0)).apply(v2(2.0, 0.0));
        assert!((r - v2(1.0, 1.0)).length() < 1e-5);
    }
}
