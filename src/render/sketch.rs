//! Two-pass "sticker" builder: outlined parts first draw a fat ink silhouette, then every
//! part is filled in order. Outlines therefore only appear on the outer edge of the union
//! of outlined parts, which keeps tiny chibis clean (no inner lines between head/hair/body).

use macroquad::color::Color;
use macroquad::math::Vec2;

use super::palette;
use super::shapes::{Affine, Mesh, ellipse_pts, v2};

pub const OUTLINE: f32 = 2.0;

enum Geom {
    Fill(Vec<Vec2>),
    Line(Vec<Vec2>, f32, bool),
}

struct Prim {
    geom: Geom,
    color: Color,
    outlined: bool,
    inked: Option<f32>,
}

#[derive(Default)]
pub struct Sketch {
    prims: Vec<Prim>,
}

impl Sketch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Recolor every primitive (used for alternative character outfits).
    pub fn remap_colors(&mut self, f: &dyn Fn(Color) -> Color) {
        for p in &mut self.prims {
            p.color = f(p.color);
        }
    }

    fn push(&mut self, geom: Geom, color: Color, outlined: bool, inked: Option<f32>) {
        self.prims.push(Prim {
            geom,
            color,
            outlined,
            inked,
        });
    }

    /// Outlined convex/star-shaped polygon.
    pub fn sil(&mut self, pts: Vec<Vec2>, color: Color) {
        self.push(Geom::Fill(pts), color, true, None);
    }

    /// Fill only (details painted on top of the silhouette).
    pub fn detail(&mut self, pts: Vec<Vec2>, color: Color) {
        self.push(Geom::Fill(pts), color, false, None);
    }

    /// Fill with its own thin ink outline drawn in the fill pass.
    pub fn inked(&mut self, pts: Vec<Vec2>, color: Color, w: f32) {
        self.push(Geom::Fill(pts), color, false, Some(w));
    }

    /// Thick polyline that contributes to the silhouette outline.
    pub fn sil_line(&mut self, pts: Vec<Vec2>, w: f32, color: Color) {
        self.push(Geom::Line(pts, w, false), color, true, None);
    }

    /// Closed thick ring painted as a detail (halos, rims).
    pub fn ring(&mut self, pts: Vec<Vec2>, w: f32, color: Color) {
        self.push(Geom::Line(pts, w, true), color, false, None);
    }

    /// Outlined part that also keeps a thin ink line where it overlaps other parts.
    pub fn sil_front(&mut self, pts: Vec<Vec2>, color: Color) {
        self.push(Geom::Fill(pts.clone()), color, true, None);
        self.push(Geom::Fill(pts), color, false, Some(OUTLINE));
    }

    /// Thick polyline painted as a detail.
    pub fn line(&mut self, pts: Vec<Vec2>, w: f32, color: Color) {
        self.push(Geom::Line(pts, w, false), color, false, None);
    }

    pub fn sil_ellipse(&mut self, c: Vec2, rx: f32, ry: f32, rot: f32, color: Color) {
        self.sil(ell(c, rx, ry, rot), color);
    }

    pub fn ellipse(&mut self, c: Vec2, rx: f32, ry: f32, rot: f32, color: Color) {
        self.detail(ell(c, rx, ry, rot), color);
    }

    pub fn sil_circle(&mut self, c: Vec2, r: f32, color: Color) {
        self.sil(ell(c, r, r, 0.0), color);
    }

    pub fn circle(&mut self, c: Vec2, r: f32, color: Color) {
        self.detail(ell(c, r, r, 0.0), color);
    }

    /// Build the triangle mesh (alpha multiplies every color).
    pub fn mesh(&self, alpha: f32) -> Mesh {
        let mut m = Mesh::new();
        let ink = palette::fade(palette::INK, alpha);
        for p in self.prims.iter().filter(|p| p.outlined) {
            match &p.geom {
                Geom::Fill(pts) => {
                    m.fan(pts, ink);
                    m.stroke(pts, OUTLINE * 2.0, ink, true);
                }
                Geom::Line(pts, w, closed) => m.stroke(pts, w + OUTLINE * 2.0, ink, *closed),
            }
        }
        for p in &self.prims {
            let c = palette::fade(p.color, alpha);
            match &p.geom {
                Geom::Fill(pts) => {
                    m.fan(pts, c);
                    if let Some(w) = p.inked {
                        m.stroke(pts, w, ink, true);
                    }
                }
                Geom::Line(pts, w, closed) => m.stroke(pts, *w, c, *closed),
            }
        }
        m
    }

    /// Draw through `xf` (local -> logical coordinates); `alpha` 0..1 fades everything.
    pub fn render(&self, xf: &Affine, alpha: f32) {
        if self.prims.is_empty() || alpha <= 0.0 {
            return;
        }
        let mut m = self.mesh(alpha);
        m.transform(xf);
        m.draw();
    }
}

fn ell(c: Vec2, rx: f32, ry: f32, rot: f32) -> Vec<Vec2> {
    let n = ((rx.max(ry) * 1.6) as usize).clamp(10, 40);
    ellipse_pts(c, rx, ry, rot, n)
}

/// Shorthand for polygons from `(x, y)` tuples.
pub fn pts(list: &[(f32, f32)]) -> Vec<Vec2> {
    list.iter().map(|&(x, y)| v2(x, y)).collect()
}

/// Same list mirrored horizontally (x -> -x), order reversed to keep winding.
pub fn mirror(list: &[(f32, f32)]) -> Vec<Vec2> {
    list.iter().rev().map(|&(x, y)| v2(-x, y)).collect()
}
