//! Backgrounds (DESIGN §6 and DESIGN-BACKGROUNDS): the sketchbook page plus seven
//! unlockable places drawn in the same flat-ink language. Static geometry is baked once
//! per background and band (never a render target: Android GLES), then re-emitted each
//! frame with a parallax offset; animated detail is built per frame into one reused mesh.

use std::cell::RefCell;

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::palette as pal;
use super::shapes::{Mesh, star_pts, v2};
use super::{LOGICAL_H, LOGICAL_W};
use crate::content::backgrounds;

mod bedroom;
mod city;
mod dome;
mod farm;
mod legends;
mod manga;
mod shrine;

const GRID: f32 = 24.0;
const MARGIN_X: f32 = 34.0;

/// Background, grid color and how "night" (0..1) / "cosmic" (0..1) the sky is at a height.
pub fn sky_at(height_m: f32) -> (Color, Color, f32, f32) {
    let step = |from: f32| ((height_m - from) / 100.0).clamp(0.0, 1.0);
    let (sunset, night, cosmic) = (step(1500.0), step(3000.0), step(5000.0));
    let mut bg = pal::lerp(pal::PAPER, pal::SUNSET, sunset);
    let mut grid = pal::lerp(pal::PAPER_GRID, pal::SUNSET_GRID, sunset);
    bg = pal::lerp(bg, pal::NIGHT, night);
    grid = pal::lerp(grid, pal::NIGHT_GRID, night);
    bg = pal::lerp(bg, pal::COSMIC, cosmic);
    grid = pal::lerp(grid, pal::COSMIC_GRID, cosmic);
    (bg, grid, night, cosmic)
}

pub(crate) fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x2545_F491) ^ 0x9E37_79B9;
    x ^= x >> 13;
    x = x.wrapping_mul(0x5bd1_e995);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Exact palette hex from a recipe stop.
pub(crate) const fn hex(v: u32) -> Color {
    Color::from_rgba((v >> 16) as u8, (v >> 8) as u8, v as u8, 255)
}

/// One recipe's three colors after the 100 m band lerp.
#[derive(Clone, Copy)]
pub(crate) struct Colors {
    pub base: Color,
    pub pattern: Color,
    pub accent: Color,
}

/// Thickness/position weights of the 1500 / 3000 / 5000 m steps.
#[derive(Clone, Copy)]
pub(crate) struct Weights(pub [f32; 3]);

impl Weights {
    pub fn at(self, i: usize) -> f32 {
        self.0[i.min(2)]
    }
}

/// Horizontal sway baked into a cached layer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Drift {
    None,
    /// +-4 px at 0.1 Hz (DESIGN-BACKGROUNDS §3 shrine mist).
    Slow,
}

enum LayerKind {
    /// Repeats down the screen every `span` px.
    Tile { span: f32 },
    /// Baked at screen positions for the run-start camera.
    Anchor,
}

struct Layer {
    kind: LayerKind,
    f: f32,
    drift: Drift,
    verts: Vec<(Vec2, Color)>,
}

/// Where a recipe puts its cached layers.
pub(crate) struct BuildCtx {
    pub band: usize,
    pub colors: Colors,
    pub w: Weights,
    pub anchor: f32,
    layers: Vec<Layer>,
}

impl BuildCtx {
    fn tile(&mut self, span: f32, f: f32, drift: Drift, build: impl FnOnce(&mut Mesh)) {
        let mut m = Mesh::new();
        build(&mut m);
        if !m.verts.is_empty() {
            self.layers.push(Layer {
                kind: LayerKind::Tile { span },
                f,
                drift,
                verts: std::mem::take(&mut m.verts),
            });
        }
    }

    fn anchor(&mut self, f: f32, build: impl FnOnce(&mut Mesh)) {
        let mut m = Mesh::new();
        build(&mut m);
        if !m.verts.is_empty() {
            self.layers.push(Layer {
                kind: LayerKind::Anchor,
                f,
                drift: Drift::None,
                verts: std::mem::take(&mut m.verts),
            });
        }
    }
}

pub(crate) type BuildFn = fn(&mut BuildCtx);
pub(crate) type DynFn = fn(&mut Mesh, usize, Colors, Weights, f32, f32, f32);

pub(crate) struct Recipe {
    pub stops: [[u32; 3]; 4],
    pub build: BuildFn,
    pub dynamic: DynFn,
}

fn recipe(id: &str) -> Option<&'static Recipe> {
    Some(match id {
        "shrine_stairs" => &shrine::RECIPE,
        "city_pop_rooftop" => &city::RECIPE,
        "manga_final_chapter" => &manga::RECIPE,
        "dome_tour_finale" => &dome::RECIPE,
        "streamer_bedroom" => &bedroom::RECIPE,
        "server_farm" => &farm::RECIPE,
        "hall_of_legends" => &legends::RECIPE,
        _ => return None,
    })
}

/// The three recipe colors at `height_m`, lerped exactly like `sky_at` (§1.1).
pub(crate) fn colors_at(recipe: &Recipe, height_m: f32) -> (Colors, Weights) {
    let step = |from: f32| ((height_m - from) / 100.0).clamp(0.0, 1.0);
    let w = Weights([step(1500.0), step(3000.0), step(5000.0)]);
    // Same chained lerp as the sketchbook sky: each stop is fully reached once its
    // 100 m window closes, so 1500..3000 m sits on stop 1, not halfway to stop 2.
    let mix = |a: u32, b: u32, t: f32| {
        let la = |v: u32| (v >> 16) & 0xFF;
        let lb = |v: u32| (v >> 8) & 0xFF;
        let lc = |v: u32| v & 0xFF;
        let m = |x: u32, y: u32| (x as f32 * (1.0 - t) + y as f32 * t).round() as u32;
        (m(la(a), la(b)) << 16) | (m(lb(a), lb(b)) << 8) | m(lc(a), lc(b))
    };
    let chain = |i: usize| {
        let (s0, s1, s2, s3) = (
            recipe.stops[0][i],
            recipe.stops[1][i],
            recipe.stops[2][i],
            recipe.stops[3][i],
        );
        let a = mix(s0, s1, w.0[0]);
        let b = mix(a, s2, w.0[1]);
        mix(b, s3, w.0[2])
    };
    (
        Colors {
            base: hex(chain(0)),
            pattern: hex(chain(1)),
            accent: hex(chain(2)),
        },
        w,
    )
}

/// State the play screen sets at run start (anchored layers, QA overrides).
struct RunState {
    id: &'static str,
    anchor_y: f32,
    height_override: Option<f32>,
}

impl Default for RunState {
    fn default() -> Self {
        Self {
            id: backgrounds::DEFAULT_ID,
            anchor_y: 0.0,
            height_override: None,
        }
    }
}

struct Cache {
    id: &'static str,
    band: usize,
    weight_q: u32,
    anchor_q: i32,
    layers: Vec<Layer>,
}

/// Shop and gacha rows draw several backgrounds in one frame, so keep a few baked
/// variants (LRU) instead of rebuilding per icon.
const CACHE_SLOTS: usize = 6;

thread_local! {
    static RUN: RefCell<RunState> = RefCell::new(RunState::default());
    static CACHE: RefCell<Vec<Cache>> = const { RefCell::new(Vec::new()) };
    static SCRATCH: RefCell<Mesh> = RefCell::new(Mesh::new());
}

fn clear_cache() {
    CACHE.with(|c| c.borrow_mut().clear());
}

/// Called by the play screen when a run starts (DESIGN-BACKGROUNDS §8 q5): stores the
/// equipped background and the camera top so anchored layers bake at the right spot.
pub fn begin_run(bg_id: &str, camera_y: f32) {
    RUN.with(|r| {
        let mut r = r.borrow_mut();
        r.id = backgrounds::static_id(bg_id);
        r.anchor_y = camera_y;
        r.height_override = None;
    });
    clear_cache();
}

/// Swap the run background without starting a run (QA capture).
pub fn set_run_background(bg_id: &str) {
    RUN.with(|r| r.borrow_mut().id = backgrounds::static_id(bg_id));
    clear_cache();
}

/// QA capture only: draw at a fixed climb height (`--height`).
pub fn set_height_override(height_m: Option<f32>) {
    RUN.with(|r| r.borrow_mut().height_override = height_m);
    clear_cache();
}

/// Fill the 480x800 logical screen with the run's background. `camera_y` is the world y
/// at the top of the screen, `height_m` the climb height for the band colors.
pub fn draw_background(camera_y: f32, height_m: f32, time: f32) {
    draw(
        backgrounds::DEFAULT_ID,
        camera_y,
        height_m,
        time,
        Vec2::ZERO,
    );
}

/// Draw a specific background at the full screen (Wardrobe previews, gacha icons).
pub fn draw_background_id(camera_y: f32, height_m: f32, time: f32, bg_id: &str) {
    draw(
        backgrounds::static_id(bg_id),
        camera_y,
        height_m,
        time,
        Vec2::ZERO,
    );
}

/// Draw a specific background shifted by `origin`. The banner capture repeats the
/// backdrop one stage over on each side (the stage wraps at 480 px), so the tilted
/// corners stay filled at low zooms.
pub fn draw_background_at(camera_y: f32, height_m: f32, time: f32, bg_id: &str, origin: Vec2) {
    draw(
        backgrounds::static_id(bg_id),
        camera_y,
        height_m,
        time,
        origin,
    );
}

/// Viewport form for the Wardrobe stage: `bg_id` clipped to `rect`, whose top-left maps
/// to logical (0,0) of the background.
pub fn draw_background_in(rect: Rect, camera_y: f32, height_m: f32, time: f32, bg_id: &str) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    super::set_scissor(Some(rect));
    draw(
        backgrounds::static_id(bg_id),
        camera_y,
        height_m,
        time,
        v2(rect.x, rect.y),
    );
    super::set_scissor(None);
}

fn draw(id: &'static str, camera_y: f32, height_m: f32, time: f32, origin: Vec2) {
    let (height, anchor) = RUN.with(|r| {
        let r = r.borrow();
        (r.height_override.unwrap_or(height_m), r.anchor_y)
    });
    let step = |from: f32| ((height - from) / 100.0).clamp(0.0, 1.0);
    let weights = Weights([step(1500.0), step(3000.0), step(5000.0)]);
    let band = backgrounds::band_at(height).0;
    SCRATCH.with(|s| {
        let mut m = s.borrow_mut();
        m.clear();
        let Some(recipe) = recipe(id) else {
            sketch_sky(&mut m, origin, camera_y, height, time);
            m.draw();
            return;
        };
        let (colors, _) = colors_at(recipe, height);
        m.rect(
            Rect::new(origin.x, origin.y, LOGICAL_W, LOGICAL_H),
            colors.base,
        );
        let slot = ensure_cache(recipe, id, height, band, weights, anchor);
        let sin = (time * std::f32::consts::TAU * 0.1).sin() * 4.0;
        CACHE.with(|c| {
            if let Some(cache) = c.borrow().get(slot) {
                for layer in &cache.layers {
                    let dx = if layer.drift == Drift::Slow { sin } else { 0.0 };
                    match layer.kind {
                        LayerKind::Tile { span } => {
                            let mut y = -(camera_y * layer.f).rem_euclid(span);
                            while y < LOGICAL_H {
                                emit(&mut m, layer, v2(dx + origin.x, y + origin.y));
                                y += span;
                            }
                        }
                        LayerKind::Anchor => {
                            let y = -(camera_y - anchor) * layer.f;
                            emit(&mut m, layer, v2(dx + origin.x, y + origin.y));
                        }
                    }
                }
            }
        });
        (recipe.dynamic)(&mut m, band, colors, weights, height, camera_y, time);
        let _ = origin;
        m.draw();
    });
}

fn emit(m: &mut Mesh, layer: &Layer, off: Vec2) {
    for (p, color) in &layer.verts {
        m.verts.push((*p + off, *color));
    }
}

/// Index of the baked variant in the cache, building it (and evicting the oldest)
/// when the background / band / lerp weight changed.
fn ensure_cache(
    recipe: &'static Recipe,
    id: &'static str,
    height: f32,
    band: usize,
    weights: Weights,
    anchor: f32,
) -> usize {
    let q =
        (((height - backgrounds::BAND_STARTS[band]) / 100.0).clamp(0.0, 1.0) * 10.0).round() as u32;
    let aq = (anchor * 4.0).round() as i32;
    let hit = CACHE.with(|c| {
        c.borrow()
            .iter()
            .position(|k| k.id == id && k.band == band && k.weight_q == q && k.anchor_q == aq)
    });
    if let Some(i) = hit {
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            let entry = c.remove(i);
            c.push(entry);
            c.len() - 1
        })
    } else {
        let (colors, _) = colors_at(recipe, height);
        let mut ctx = BuildCtx {
            band,
            colors,
            w: weights,
            anchor,
            layers: Vec::new(),
        };
        (recipe.build)(&mut ctx);
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() >= CACHE_SLOTS {
                c.remove(0);
            }
            c.push(Cache {
                id,
                band,
                weight_q: q,
                anchor_q: aq,
                layers: ctx.layers,
            });
            c.len() - 1
        })
    }
}

/// The base fill of a background at `height_m` (Wardrobe swatch stripes).
pub fn base_color(id: &str, height_m: f32) -> Color {
    let id = backgrounds::static_id(id);
    match recipe(id) {
        Some(r) => colors_at(r, height_m).0.base,
        None => sky_at(height_m).0,
    }
}

/// The default sketchbook page, unchanged from the original rendering.
fn sketch_sky(m: &mut Mesh, origin: Vec2, camera_y: f32, height_m: f32, time: f32) {
    let (bg, grid, night, cosmic) = sky_at(height_m);
    m.rect(Rect::new(origin.x, origin.y, LOGICAL_W, LOGICAL_H), bg);
    let off = (-camera_y).rem_euclid(GRID);
    let mut y = origin.y + off - GRID;
    while y < LOGICAL_H + origin.y {
        m.rect(Rect::new(origin.x, y, LOGICAL_W, 1.0), grid);
        y += GRID;
    }
    let mut x = GRID / 2.0;
    while x < LOGICAL_W {
        m.rect(Rect::new(x + origin.x, origin.y, 1.0, LOGICAL_H), grid);
        x += GRID;
    }
    let margin = pal::with_alpha(pal::MARGIN, 1.0 - 0.7 * night);
    m.rect(
        Rect::new(MARGIN_X + origin.x, origin.y, 1.0, LOGICAL_H),
        margin,
    );
    if night > 0.0 {
        let span = LOGICAL_H + 200.0;
        for i in 0..24u32 {
            let sx = hash(i * 3) * LOGICAL_W + origin.x;
            let sy = (hash(i * 3 + 1) * span - camera_y * 0.15).rem_euclid(span) - 100.0 + origin.y;
            let tw = 0.5 + 0.5 * (time * (1.5 + hash(i * 3 + 2) * 2.5) + i as f32).sin();
            let r = 1.0 + hash(i * 7) * 1.2;
            m.disc(
                v2(sx, sy),
                r,
                pal::with_alpha(pal::WHITE, night * (0.35 + 0.65 * tw)),
            );
        }
    }
    if cosmic > 0.0 {
        let span = LOGICAL_H + 200.0;
        for i in 0..18u32 {
            let sx = hash(i * 5 + 100) * LOGICAL_W + origin.x;
            let sy =
                (hash(i * 5 + 101) * span - camera_y * 0.08).rem_euclid(span) - 100.0 + origin.y;
            let tw = 0.5 + 0.5 * (time * 2.0 + i as f32 * 1.7).sin();
            let c = if i.is_multiple_of(2) {
                pal::GOLD
            } else {
                pal::MONEY
            };
            let r = 2.0 + 2.0 * tw;
            m.fan(
                &star_pts(v2(sx, sy), r, r * 0.35, 4, 0.0),
                pal::with_alpha(c, cosmic * (0.4 + 0.6 * tw)),
            );
        }
    }
}

/// Rounded rectangle fill for the recipe modules.
pub(crate) fn rrect(m: &mut Mesh, r: Rect, radius: f32, color: Color) {
    m.poly(&super::shapes::rounded_rect_pts(r, radius), color);
}

/// Diamond centered at `c` (w wide, h tall).
pub(crate) fn diamond(m: &mut Mesh, c: Vec2, w: f32, h: f32, color: Color) {
    m.quad(
        v2(c.x, c.y - h),
        v2(c.x + w, c.y),
        v2(c.x, c.y + h),
        v2(c.x - w, c.y),
        color,
    );
}

/// One arc of `n` points, y down (radians; 0 is right, -PI/2 is up).
pub(crate) fn arc(c: Vec2, r: f32, a0: f32, a1: f32, n: usize) -> Vec<Vec2> {
    (0..=n)
        .map(|i| {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            v2(c.x + a.cos() * r, c.y + a.sin() * r)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sky_bands() {
        assert_eq!(sky_at(0.0).0, pal::PAPER);
        assert_eq!(sky_at(2000.0).0, pal::SUNSET);
        assert_eq!(sky_at(4000.0).1, pal::NIGHT_GRID);
        assert_eq!(sky_at(9000.0).0, pal::COSMIC);
        let mid = sky_at(1550.0).0;
        assert!(mid != pal::PAPER && mid != pal::SUNSET);
    }

    #[test]
    fn stops_lerp_to_the_band_colors() {
        let r = recipe("shrine_stairs").unwrap();
        assert_eq!(colors_at(r, 0.0).0.base, hex(0xF7F1EC));
        assert_eq!(colors_at(r, 2000.0).0.base, hex(0xFCE5D3));
        assert_eq!(colors_at(r, 4000.0).0.base, hex(0x1C1A2C));
        assert_eq!(colors_at(r, 9000.0).0.base, hex(0x0F1F24));
        // Mid-lerp differs from both stops.
        let mid = colors_at(r, 1550.0).0.base;
        assert!(mid != hex(0xF7F1EC) && mid != hex(0xFCE5D3));
    }

    #[test]
    fn every_background_has_a_recipe() {
        for def in backgrounds::BACKGROUNDS {
            if def.id == backgrounds::DEFAULT_ID {
                continue;
            }
            assert!(recipe(def.id).is_some(), "no recipe for {}", def.id);
        }
    }

    #[test]
    fn each_recipe_bakes_layers_without_panicking() {
        for def in backgrounds::BACKGROUNDS {
            let Some(r) = recipe(def.id) else {
                continue;
            };
            for band in 0..4 {
                let (colors, w) = colors_at(r, [0.0, 2000.0, 4000.0, 9000.0][band]);
                let mut ctx = BuildCtx {
                    band,
                    colors,
                    w,
                    anchor: 0.0,
                    layers: Vec::new(),
                };
                (r.build)(&mut ctx);
                assert!(
                    !ctx.layers.is_empty(),
                    "{} band {band} has no layers",
                    def.id
                );
                let mut m = Mesh::new();
                (r.dynamic)(&mut m, band, colors, w, 4000.0, 0.0, 1.5);
            }
        }
    }
}
