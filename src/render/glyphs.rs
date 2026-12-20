//! The game's own glyph cache. macroquad's re-uploads its whole font atlas texture for
//! every newly rasterized glyph, and its atlas doubles in size whenever a glyph lands
//! near the right edge (an off-by-a-gap check), so over a session it reached 8192 px and
//! each new glyph (the first height digits of a run) pushed ~268 MB to the GPU. Here every
//! face shares one fixed 2048 px atlas packed in shelves, and a new glyph uploads just
//! its own pixels.

use std::cell::RefCell;
use std::collections::HashMap;

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};
use macroquad::texture::{DrawTextureParams, FilterMode, Image, Texture2D, draw_texture_ex};

/// Stands for a drawn gold coin inside any text: money amounts write it where `$` used
/// to be (`format!("+{COIN}{n}")`). Unicode private use, so no font has a glyph for it.
pub const COIN: char = '\u{E000}';
/// Room the coin takes in a line, and its diameter, in ems.
const COIN_ADVANCE: f32 = 0.9;
const COIN_DIAMETER: f32 = 0.74;

/// Side of the atlas texture, in pixels.
const ATLAS: u16 = 2048;
/// Empty pixels kept around each glyph so linear filtering never bleeds neighbours in.
const PAD: u16 = 1;

/// A loaded font face (cheap handle into the shared cache).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Font(u8);

#[derive(Clone, Copy, Debug)]
struct Glyph {
    /// Where the bitmap sits in the atlas (empty for blank glyphs such as space).
    uv: Rect,
    /// Bitmap offset from the pen position, in raster px (fontdue: `ymin` is up).
    xmin: f32,
    ymin: f32,
    advance: f32,
}

/// One row of the atlas holding glyphs up to `h` px tall.
struct Shelf {
    y: u16,
    h: u16,
    x: u16,
}

struct Cache {
    faces: Vec<fontdue::Font>,
    glyphs: HashMap<(Font, char, u16), Glyph>,
    texture: Option<Texture2D>,
    /// The texture replaced by a reset; kept alive until the next reset so draws already
    /// batched this frame still find it.
    retired: Option<Texture2D>,
    shelves: Vec<Shelf>,
    /// First free y below the shelves.
    next_y: u16,
    /// Reused per-draw glyph placements: (corner, size, atlas rect).
    layout: Vec<(Vec2, Vec2, Rect)>,
    /// Reused per-draw coin centers (relative to the origin).
    coins: Vec<Vec2>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache {
        faces: Vec::new(),
        glyphs: HashMap::new(),
        texture: None,
        retired: None,
        shelves: Vec::new(),
        next_y: 0,
        layout: Vec::new(),
        coins: Vec::new(),
    });
}

/// Parse a TTF; needs no GL context (the atlas is created on first use).
pub fn load(bytes: &[u8]) -> Result<Font, String> {
    let face = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
        .map_err(|e| e.to_string())?;
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        c.faces.push(face);
        Ok(Font((c.faces.len() - 1) as u8))
    })
}

impl Cache {
    fn texture(&mut self) -> Texture2D {
        self.texture
            .get_or_insert_with(|| {
                let t = Texture2D::from_rgba8(
                    ATLAS,
                    ATLAS,
                    &vec![0; ATLAS as usize * ATLAS as usize * 4],
                );
                t.set_filter(FilterMode::Linear);
                t
            })
            .clone()
    }

    /// Room for a `w x h` bitmap: the first shelf of a fitting height with space left,
    /// else a new shelf. `None` when the atlas is full.
    fn place(&mut self, w: u16, h: u16) -> Option<(u16, u16)> {
        let (w, h) = (w + PAD * 2, h + PAD * 2);
        // Shelves up to a third taller than the glyph keep the waste low.
        if let Some(s) = self
            .shelves
            .iter_mut()
            .find(|s| s.h >= h && s.h <= h + h / 3 + 2 && s.x + w <= ATLAS)
        {
            let at = (s.x, s.y);
            s.x += w;
            return Some((at.0 + PAD, at.1 + PAD));
        }
        if self.next_y + h > ATLAS || w > ATLAS {
            return None;
        }
        self.shelves.push(Shelf {
            y: self.next_y,
            h,
            x: w,
        });
        let at = (PAD, self.next_y + PAD);
        self.next_y += h;
        Some(at)
    }

    /// Start over on a fresh texture once the atlas is full.
    fn reset(&mut self) {
        self.glyphs.clear();
        self.shelves.clear();
        self.next_y = 0;
        self.retired = self.texture.take();
    }

    fn glyph(&mut self, font: Font, ch: char, px: u16) -> Glyph {
        if let Some(g) = self.glyphs.get(&(font, ch, px)) {
            return *g;
        }
        if ch == COIN {
            return Glyph {
                uv: Rect::new(0.0, 0.0, 0.0, 0.0),
                xmin: 0.0,
                ymin: 0.0,
                advance: COIN_ADVANCE * f32::from(px),
            };
        }
        let (m, coverage) = self.faces[font.0 as usize].rasterize(ch, f32::from(px));
        let (w, h) = (m.width as u16, m.height as u16);
        let mut uv = Rect::new(0.0, 0.0, 0.0, 0.0);
        if w > 0 && h > 0 {
            let spot = match self.place(w, h) {
                Some(spot) => Some(spot),
                None => {
                    self.reset();
                    self.place(w, h)
                }
            };
            if let Some((x, y)) = spot {
                let bytes = coverage.iter().flat_map(|&a| [255, 255, 255, a]).collect();
                let image = Image {
                    bytes,
                    width: w,
                    height: h,
                };
                self.texture().update_part(
                    &image,
                    i32::from(x),
                    i32::from(y),
                    i32::from(w),
                    i32::from(h),
                );
                uv = Rect::new(f32::from(x), f32::from(y), f32::from(w), f32::from(h));
            }
        }
        let g = Glyph {
            uv,
            xmin: m.xmin as f32,
            ymin: m.ymin as f32,
            advance: m.advance_width,
        };
        self.glyphs.insert((font, ch, px), g);
        g
    }

    fn kern(&self, font: Font, a: char, b: char, px: u16) -> f32 {
        if a == COIN || b == COIN {
            return 0.0;
        }
        self.faces[font.0 as usize]
            .horizontal_kern(a, b, f32::from(px))
            .unwrap_or(0.0)
    }
}

/// Advance width of `s` rasterized at `px` and drawn at `scale` logical units per pixel.
pub fn width(font: Font, s: &str, px: u16, scale: f32) -> f32 {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            if let Some(p) = prev {
                w += c.kern(font, p, ch, px);
            }
            w += c.glyph(font, ch, px).advance;
            prev = Some(ch);
        }
        w * scale
    })
}

/// Rasterize `s` now so drawing it later costs no upload.
pub fn warm(font: Font, s: &str, px: u16) {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        for ch in s.chars() {
            c.glyph(font, ch, px);
        }
    });
}

/// Draw `s` with its baseline origin at `origin`, rasterized at `px` and drawn at `scale`
/// logical units per pixel, rotated `rot` radians around the origin. Each `(offset,
/// color)` stamp draws the whole string shifted by `offset`, in order (outline stamps,
/// then the fill), with the glyph layout worked out once.
pub fn draw(
    font: Font,
    s: &str,
    px: u16,
    scale: f32,
    origin: Vec2,
    rot: f32,
    stamps: &[(Vec2, Color)],
) {
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        let (sin, cos) = rot.sin_cos();
        let mut layout = std::mem::take(&mut c.layout);
        let mut coins = std::mem::take(&mut c.coins);
        layout.clear();
        coins.clear();
        let em = f32::from(px);
        let mut pen = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            if let Some(p) = prev {
                pen += c.kern(font, p, ch, px);
            }
            prev = Some(ch);
            if ch == COIN {
                // Centered in its slot, on the middle of the capitals.
                let (lx, ly) = ((pen + COIN_ADVANCE * em / 2.0) * scale, -0.365 * em * scale);
                coins.push(Vec2::new(lx * cos - ly * sin, lx * sin + ly * cos));
                pen += COIN_ADVANCE * em;
                continue;
            }
            let g = c.glyph(font, ch, px);
            let left = pen + g.xmin;
            pen += g.advance;
            if g.uv.w == 0.0 {
                continue;
            }
            // Top-left of the bitmap relative to the origin, then rotated about it.
            let (lx, ly) = (left * scale, -(g.uv.h + g.ymin) * scale);
            let corner = Vec2::new(lx * cos - ly * sin, lx * sin + ly * cos);
            layout.push((corner, Vec2::new(g.uv.w * scale, g.uv.h * scale), g.uv));
        }
        // After the glyphs: a reset while laying out swaps the texture.
        let texture = c.texture();
        for &(offset, color) in stamps {
            for &(corner, size, uv) in &layout {
                let at = origin + offset + corner;
                draw_texture_ex(
                    &texture,
                    at.x,
                    at.y,
                    color,
                    DrawTextureParams {
                        dest_size: Some(size),
                        source: Some(uv),
                        rotation: rot,
                        pivot: Some(at),
                        ..Default::default()
                    },
                );
            }
        }
        if !coins.is_empty() {
            let alpha = stamps.last().map_or(1.0, |s| s.1.a);
            let size = COIN_DIAMETER * em * scale / 0.88;
            let face = super::palette::with_alpha(super::palette::GOLD, alpha);
            for &center in &coins {
                super::icons::coin(origin + center, size, face);
            }
        }
        c.layout = layout;
        c.coins = coins;
    });
}

/// A plain stamp list for unoutlined text.
pub fn solid(color: Color) -> [(Vec2, Color); 1] {
    [(Vec2::ZERO, color)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cache() -> Cache {
        Cache {
            faces: Vec::new(),
            glyphs: HashMap::new(),
            texture: None,
            retired: None,
            shelves: Vec::new(),
            next_y: 0,
            layout: Vec::new(),
            coins: Vec::new(),
        }
    }

    #[test]
    fn shelves_pack_similar_heights_side_by_side() {
        let mut c = cache();
        let a = c.place(10, 20).unwrap();
        let b = c.place(12, 18).unwrap();
        assert_eq!(a.1, b.1, "same shelf");
        assert!(b.0 >= a.0 + 10 + PAD, "no overlap");
        let tall = c.place(10, 60).unwrap();
        assert!(tall.1 > a.1, "a much taller glyph opens a new shelf");
    }

    #[test]
    fn a_full_atlas_reports_no_room() {
        let mut c = cache();
        let mut placed = 0;
        while c.place(500, 500).is_some() {
            placed += 1;
            assert!(placed < 100);
        }
        assert_eq!(placed, 16, "4 x 4 blocks of 502 px in 2048");
    }
}
