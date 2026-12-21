//! Height ruler on the right edge (a tick every 100 m) and the rainbow line that cuts
//! across the screen at the big milestones, with a confetti burst when passed. Special
//! events get their own marker lines on the same band: a dashed line in the event color
//! with the event name at the start, and a black-and-white checkered finish line.

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::danmaku::MILESTONES;
use super::events::ActiveEvent;
use super::particles::{Particles, Shape, hash01};
use super::platforms::FLOOR_Y;
use super::stages::{self, Stage};
use super::{GameState, PX_PER_M};
use crate::render::palette::{self as pal, rgb};
use crate::render::shapes::Mesh;
use crate::render::{self, Align, Fonts};

const MINOR_EVERY_M: u32 = 5;
const SEGMENT_W: f32 = 12.0;
const CONFETTI_COUNT: u32 = 60;
const CONFETTI_COLORS: [u32; 6] = [0xFF2D55, 0xFF9F0A, 0xFACC15, 0x30D158, 0x0A84FF, 0xBF5AF2];
/// Dashed event start line: dash and gap widths in px.
const DASH_W: f32 = 14.0;
const DASH_GAP: f32 = 8.0;
/// Checkered finish line: square cell width and row height in px.
const FINISH_CELL_W: f32 = 10.0;
const FINISH_ROW_H: f32 = 4.0;
const FINISH_ROWS: usize = 2;

/// Stage finish line: bigger checker cells, more rows, and the next stage's name.
const STAGE_CELL_W: f32 = 16.0;
const STAGE_ROW_H: f32 = 8.0;
const STAGE_ROWS: usize = 3;
const STAGE_LINES: [(u32, Stage); 2] = [
    (stages::STAGE_2_M, Stage::Two),
    (stages::WORLDS_END_M, Stage::WorldsEnd),
];

fn stage_at_line(m: u32) -> Option<Stage> {
    STAGE_LINES.iter().find(|(at, _)| *at == m).map(|&(_, s)| s)
}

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

/// Visible meter band on screen as `(lo, hi)` (bottom..top of the screen); the range
/// `draw` uses for ticks and marker lines.
pub fn visible_band(g: &GameState) -> (u32, u32) {
    let h = render::LOGICAL_H;
    let lo = ((FLOOR_Y - g.cam_top - h) / PX_PER_M).floor().max(0.0) as u32;
    let hi = ((FLOOR_Y - g.cam_top) / PX_PER_M).ceil().max(0.0) as u32;
    (lo, hi)
}

pub fn draw(g: &GameState, fonts: &Fonts) {
    let (lo, hi) = visible_band(g);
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
        if m >= lo && m <= hi && stage_at_line(m).is_none() {
            draw_milestone_line(g, fonts, m);
        }
    }
    for (m, stage) in STAGE_LINES {
        // The banner rides above the line, so start drawing a little before it shows.
        if m + 6 >= lo && m <= hi + 2 {
            draw_stage_line(g, fonts, m, stage);
        }
    }
    for mark in g.event_marks() {
        if mark.start_m >= lo && mark.start_m <= hi {
            draw_event_start(g, fonts, mark);
        }
        let end = mark.end_m();
        if end >= lo && end <= hi {
            draw_finish_line(g, end);
        }
    }
}

/// Event start marker, the event's counterpart of the rainbow milestone line: a dashed
/// line in the event color across the screen, with the event name where the milestone
/// line carries the height.
fn draw_event_start(g: &GameState, fonts: &Fonts, mark: &ActiveEvent) {
    let y = screen_y(g, mark.start_m);
    let passed = g.height_m() >= mark.start_m;
    let alpha = if passed { 0.45 } else { 0.9 };
    let col = pal::with_alpha(mark.kind.glow(), alpha);
    let mut mesh = Mesh::new();
    let mut x = 0.0;
    while x + DASH_W <= render::LOGICAL_W {
        mesh.rect(Rect::new(x, y - 2.0, DASH_W, 4.0), col);
        x += DASH_W + DASH_GAP;
    }
    mesh.draw();
    render::draw_text(
        &fonts.bold,
        mark.kind.label(),
        13.0,
        Vec2::new(8.0, y - 7.0),
        pal::with_alpha(mark.kind.glow(), 0.95),
        Align::Left,
        Some((pal::with_alpha(pal::WHITE, 0.9), 2.0)),
    );
}

/// Event finish marker: a black-and-white checkered line across the screen at the end
/// of the event.
fn draw_finish_line(g: &GameState, end_m: u32) {
    let y = screen_y(g, end_m);
    let passed = g.height_m() >= end_m;
    let alpha = if passed { 0.45 } else { 0.9 };
    let band_h = FINISH_ROWS as f32 * FINISH_ROW_H;
    let cols = (render::LOGICAL_W / FINISH_CELL_W).ceil() as usize + 1;
    let mut mesh = Mesh::new();
    for row in 0..FINISH_ROWS {
        for i in 0..cols {
            let dark = (i + row) % 2 == 0;
            let c = if dark { pal::INK } else { pal::WHITE };
            mesh.rect(
                Rect::new(
                    i as f32 * FINISH_CELL_W,
                    y - band_h / 2.0 + row as f32 * FINISH_ROW_H,
                    FINISH_CELL_W,
                    FINISH_ROW_H,
                ),
                pal::with_alpha(c, alpha),
            );
        }
    }
    mesh.draw();
}

/// The line into the next stage: a thick checkered band framed in ink, posts at both
/// screen edges and the stage's name on a ribbon above it.
fn draw_stage_line(g: &GameState, fonts: &Fonts, m: u32, stage: Stage) {
    let y = screen_y(g, m);
    let passed = g.stage() >= stage;
    let alpha = if passed { 0.5 } else { 1.0 };
    let band_h = STAGE_ROWS as f32 * STAGE_ROW_H;
    let top = y - band_h / 2.0;
    let w = render::LOGICAL_W;
    let mut mesh = Mesh::new();
    mesh.rect(
        Rect::new(0.0, top - 3.0, w, band_h + 6.0),
        pal::with_alpha(pal::INK, alpha),
    );
    let cols = (w / STAGE_CELL_W).ceil() as usize + 1;
    for row in 0..STAGE_ROWS {
        for i in 0..cols {
            if (i + row) % 2 == 0 {
                continue;
            }
            mesh.rect(
                Rect::new(
                    i as f32 * STAGE_CELL_W,
                    top + row as f32 * STAGE_ROW_H,
                    STAGE_CELL_W,
                    STAGE_ROW_H,
                ),
                pal::with_alpha(pal::WHITE, alpha),
            );
        }
    }
    let gold = pal::with_alpha(pal::GOLD, alpha);
    for x in [6.0, w - 6.0] {
        mesh.rect(
            Rect::new(x - 4.0, top - 70.0, 8.0, band_h + 76.0),
            pal::with_alpha(pal::INK, alpha),
        );
        mesh.rect(Rect::new(x - 2.0, top - 68.0, 4.0, band_h + 72.0), gold);
        mesh.disc(
            Vec2::new(x, top - 72.0),
            6.0,
            pal::with_alpha(pal::INK, alpha),
        );
        mesh.disc(Vec2::new(x, top - 72.0), 4.0, gold);
    }
    let ribbon = Rect::new(w / 2.0 - 110.0, top - 46.0, 220.0, 34.0);
    mesh.rect(
        Rect::new(
            ribbon.x - 2.0,
            ribbon.y - 2.0,
            ribbon.w + 4.0,
            ribbon.h + 4.0,
        ),
        pal::with_alpha(pal::INK, alpha),
    );
    let n = (ribbon.w / SEGMENT_W).ceil() as usize;
    for i in 0..n {
        let x = ribbon.x + i as f32 * SEGMENT_W;
        let seg_w = SEGMENT_W.min(ribbon.x + ribbon.w - x);
        let col = rainbow(i as f32 * 0.18 + g.time * 1.5);
        mesh.rect(
            Rect::new(x, ribbon.y, seg_w, ribbon.h),
            pal::with_alpha(col, alpha),
        );
    }
    mesh.draw();
    render::draw_text(
        &fonts.bold,
        stage.title(),
        22.0,
        // `draw_text` takes the cap top: center the capitals in the ribbon.
        Vec2::new(
            w / 2.0,
            ribbon.y + (ribbon.h - 22.0 * render::CAP_HEIGHT) / 2.0,
        ),
        pal::with_alpha(pal::WHITE, alpha),
        Align::Center,
        Some((pal::with_alpha(pal::INK, alpha), 3.0)),
    );
    render::draw_text(
        &fonts.bold,
        &format!("{} M", super::hud::fmt_thousands(m)),
        13.0,
        Vec2::new(16.0, top - 6.0 - 13.0 * render::CAP_HEIGHT),
        pal::with_alpha(pal::INK, alpha),
        Align::Left,
        Some((pal::with_alpha(pal::WHITE, 0.9 * alpha), 2.0)),
    );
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

    #[test]
    fn visible_band_covers_the_screen() {
        let mut g = GameState::new(
            crate::game::Loadout {
                character: "mochi_tan",
                hat: "none",
                trail: "ink_dust",
                skin: "sketchbook_mint",
                background: "sketchbook_page",
                outfit: 0,
            },
            3,
        );
        g.cam_top = 0.0;
        assert_eq!(visible_band(&g), (0, 74));
        g.cam_top = FLOOR_Y - 1000.0 * PX_PER_M;
        // The screen shows LOGICAL_H px = 96 m below the top.
        assert_eq!(visible_band(&g), (904, 1000));
    }
}
