//! Drawing of the playfield: platforms, power_ups, enemies and the player.

use std::f32::consts::PI;

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::GameState;
use super::entities::{Enemy, EnemyKind, PowerUp, PowerUpKind};
use super::events::EventKind;
use super::platforms::{self, PAD_H, PAD_W, Platform, PlatformKind, SHATTER_TIME, VANISH_TIME};
use super::player::Flight;
use crate::render::palette::{self as pal, rgb};
use crate::render::shapes::{Affine, Mesh, arc_pts, ellipse_pts, rounded_rect_pts, v2};
use crate::render::{self, Align, Fonts, PlatformLook, Pose};

const ON_SCREEN_MARGIN: f32 = 60.0;

fn visible(screen_y: f32) -> bool {
    (-ON_SCREEN_MARGIN..render::LOGICAL_H + ON_SCREEN_MARGIN).contains(&screen_y)
}

pub fn draw_world(g: &GameState, fonts: &Fonts) {
    render::draw_background_id(
        g.cam_top,
        g.background_height(),
        g.time,
        g.loadout.background,
    );
    // Background layer: pads and the player draw on top of the combo.
    super::ruler::draw(g, fonts);
    super::hud::draw_combo(g, fonts);
    super::danmaku::draw(&g.chat, fonts);
    // During a stage transition the new layout appears top to bottom.
    let reveal = g.reveal_line().unwrap_or(f32::MAX);
    for p in g.platforms.iter().filter(|p| p.y - g.cam_top < reveal) {
        draw_platform(p, g, g.time);
    }
    for p in g.power_ups.iter().filter(|p| p.pos.y - g.cam_top < reveal) {
        draw_power_up(p, g.cam_top, g.time);
    }
    for e in g.enemies.iter().filter(|e| e.pos.y - g.cam_top < reveal) {
        draw_enemy(e, g.cam_top);
    }
    g.particles.draw_trail(g.cam_top, g.loadout.trail, g.time);
    draw_player(g, 0.0);
    if let Some(dx) = g.player.ghost_offset() {
        draw_player(g, dx);
    }
    g.particles.draw(g.cam_top, fonts);
    draw_power_timer(g, fonts);
    draw_hype_rgb(g.hype_rgb_intensity(), g.time);
    // Doomed (docs/chat-triggers.md): the run can no longer be saved, so the world dims
    // a little and the event label slot reads UNRECOVERABLE. Drawn last in world space;
    // the HUD renders on top of it afterwards.
    let doom = g.doomed_alpha();
    if let Some((kind, progress)) = g.active_event() {
        draw_event_glow(kind, progress, g.time, fonts, doom <= 0.0);
    }
    if g.superstar > 0.0 {
        let slot_taken = g.active_event().is_some() || doom > 0.0;
        draw_superstar_label(g, fonts, slot_taken);
    }
    if doom > 0.0 {
        render::fill_rect(
            Rect::new(0.0, 0.0, render::LOGICAL_W, render::LOGICAL_H),
            pal::with_alpha(pal::INK, doom),
        );
        let a = doom / super::DOOMED_ALPHA;
        bottom_label(
            fonts,
            "UNRECOVERABLE",
            pal::with_alpha(pal::DANGER, 0.95 * a),
            a,
        );
    }
}

/// Special event (DESIGN §2.7): the whole screen glows in the event color with a pulsing
/// border, plus a bottom progress bar and label. Drawn last in world space; the HUD
/// renders on top of it afterwards.
fn draw_event_glow(kind: EventKind, progress: f32, time: f32, fonts: &Fonts, label: bool) {
    let col = kind.glow();
    let pulse = 0.5 + 0.5 * (time * 4.0).sin();
    render::fill_rect(
        Rect::new(0.0, 0.0, render::LOGICAL_W, render::LOGICAL_H),
        pal::with_alpha(col, 0.07 + 0.05 * pulse),
    );
    let a = 0.30 + 0.35 * pulse;
    let t = 3.0 + 2.0 * pulse;
    let w = render::LOGICAL_W;
    let h = render::LOGICAL_H;
    let c = pal::with_alpha(col, a);
    render::fill_rect(Rect::new(0.0, 0.0, w, t), c);
    render::fill_rect(Rect::new(0.0, h - t, w, t), c);
    render::fill_rect(Rect::new(0.0, 0.0, t, h), c);
    render::fill_rect(Rect::new(w - t, 0.0, t, h), c);
    render::fill_rect(
        Rect::new(0.0, h - 4.0, w * progress.clamp(0.0, 1.0), 4.0),
        col,
    );
    if label {
        bottom_label(fonts, kind.label(), pal::with_alpha(col, 0.95), 1.0);
    }
}

/// Hype-train RGB treatment (owner request, DESIGN §7.3.1): a rainbow-cycling border
/// glow plus an RGB-split ghost along the screen edges, scaled by `intensity`. Drawn
/// only as a frame and edge fringes so the pads, the player and the danmaku band keep
/// their contrast; `intensity == 0` (levels 0-1, screenshots, the gallery) draws nothing.
fn draw_hype_rgb(intensity: f32, time: f32) {
    if intensity <= 0.0 {
        return;
    }
    let (w, h) = (render::LOGICAL_W, render::LOGICAL_H);
    let hue = |offset: f32| {
        let cols = [rgb(0xFF2D55), rgb(0xFF9F0A), rgb(0x30D158), rgb(0x0A84FF)];
        let x = time * 0.6 + offset;
        let i = (x.floor() as usize) % cols.len();
        pal::lerp(cols[i], cols[(i + 1) % cols.len()], x - x.floor())
    };
    // Border glow: two nested bevels whose thickness grows toward the cap.
    let t = 1.5 + 4.0 * intensity;
    let a = 0.22 + 0.5 * intensity;
    let mut m = render::Mesh::new();
    let f = 14.0;
    let offsets = [
        (0.0, 0.0, f, t, hue(0.0)),
        (0.0, h - t, f, t, hue(0.25)),
        (0.0, t, t, h - 2.0 * t, hue(0.5)),
        (w - t, t, t, h - 2.0 * t, hue(0.75)),
    ];
    for (x, y, ww, hh, col) in offsets {
        m.rect(Rect::new(x, y, ww, hh), pal::with_alpha(col, a));
    }
    m.draw();
    // RGB split: red and blue ghosts hugging each side, never over the center playfield.
    let fringe = 3.0 + 7.0 * intensity;
    let fa = 0.10 + 0.22 * intensity;
    let red = pal::with_alpha(rgb(0xFF0044), fa);
    let blue = pal::with_alpha(rgb(0x00C8FF), fa);
    let mut g = render::Mesh::new();
    g.rect(Rect::new(0.0, 0.0, fringe, h), red);
    g.rect(Rect::new(w - fringe, 0.0, fringe, h), blue);
    g.draw();
}

/// The bottom-center status label shared by special events and the doomed state.
const BOTTOM_LABEL_Y: f32 = render::LOGICAL_H - 26.0;
const BOTTOM_LABEL_SIZE: f32 = 13.0;

fn bottom_label(fonts: &Fonts, text: &str, color: Color, alpha: f32) {
    render::draw_text(
        &fonts.bold,
        text,
        BOTTOM_LABEL_SIZE,
        v2(render::LOGICAL_W / 2.0, BOTTOM_LABEL_Y),
        color,
        Align::Center,
        Some((pal::with_alpha(pal::INK, 0.75 * alpha), 1.5)),
    );
}

/// Superstar flickers in step with its timer bar over the warning seconds.
fn superstar_alpha(g: &GameState) -> f32 {
    let warn = g.superstar <= super::SUPERSTAR_WARN_S;
    if !warn || ((g.time * 8.0) as i32) % 2 == 0 {
        1.0
    } else {
        0.35
    }
}

/// `SUPERSTAR` in the event label slot, stacked one line above it when an event or
/// UNRECOVERABLE already reads there.
fn draw_superstar_label(g: &GameState, fonts: &Fonts, slot_taken: bool) {
    const SIZE: f32 = 16.0;
    let y = if slot_taken {
        BOTTOM_LABEL_Y - SIZE - 6.0
    } else {
        BOTTOM_LABEL_Y + BOTTOM_LABEL_SIZE - SIZE
    };
    let a = superstar_alpha(g);
    render::draw_text(
        &fonts.bold,
        "SUPERSTAR",
        SIZE,
        v2(render::LOGICAL_W / 2.0, y),
        pal::with_alpha(pal::GOLD, a),
        Align::Center,
        Some((pal::with_alpha(pal::INK, 0.9 * a), 2.0)),
    );
}

/// What Superstar grants, one line each, under the character's feet.
fn draw_superstar_perks(g: &GameState, fonts: &Fonts) {
    const SIZE: f32 = 12.0;
    const HALF_W: f32 = 40.0;
    let x = g.player.pos.x.clamp(HALF_W, render::LOGICAL_W - HALF_W);
    let top = g.player.pos.y - g.cam_top + 8.0;
    let a = superstar_alpha(g);
    for (i, line) in ["invincible", "super jump"].into_iter().enumerate() {
        render::draw_text(
            &fonts.bold,
            line,
            SIZE,
            v2(x, top + i as f32 * (SIZE + 4.0)),
            pal::with_alpha(pal::INK, a),
            Align::Center,
            Some((pal::with_alpha(pal::WHITE, 0.9 * a), 2.0)),
        );
    }
}

/// Lifted clear of the Student Halo rings (`54 ± 12` px above the feet) and the tallest hats.
pub const POWER_BAR_LIFT: f32 = 80.0;
pub const POWER_BAR_W: f32 = 48.0;
pub const POWER_BAR_H: f32 = 9.0;

pub fn power_bar_rect(feet: Vec2) -> Rect {
    let x = (feet.x - POWER_BAR_W / 2.0).clamp(2.0, crate::render::LOGICAL_W - POWER_BAR_W - 2.0);
    Rect::new(x, feet.y - POWER_BAR_LIFT, POWER_BAR_W, POWER_BAR_H)
}

/// Remaining flight or Superstar time rides above the character, so it reads as the
/// player's own state instead of fixed screen furniture.
fn draw_power_timer(g: &GameState, fonts: &Fonts) {
    if g.superstar > 0.0 {
        draw_superstar_timer(g, fonts);
        draw_superstar_perks(g, fonts);
    } else if let Some(power) = g.player.power {
        let feet = v2(g.player.pos.x, g.player.pos.y - g.cam_top);
        let col = match power.kind {
            Flight::LastSpurt => pal::GOLD,
            Flight::StudentHalo => pal::CYAN,
            Flight::GoddessHalo => pal::GOLD_LIGHT,
        };
        let frac = power.left / power.total;
        draw_timer_bar(fonts, feet, frac, col, Some(power.left));
    } else if g.energy > 0.0 {
        let feet = v2(g.player.pos.x, g.player.pos.y - g.cam_top);
        let frac = g.energy / super::ENERGY_S;
        draw_timer_bar(fonts, feet, frac, pal::LIME, Some(g.energy));
    }
}

/// Superstar timer: the flight bar in gold, with the remaining seconds and a flicker over
/// the last two seconds as a warning (DESIGN §2.4).
fn draw_superstar_timer(g: &GameState, fonts: &Fonts) {
    let feet = v2(g.player.pos.x, g.player.pos.y - g.cam_top);
    let frac = g.superstar / super::SUPERSTAR_S;
    let alpha = superstar_alpha(g);
    let left = (alpha == 1.0).then_some(g.superstar);
    draw_timer_bar(fonts, feet, frac, pal::with_alpha(pal::GOLD, alpha), left);
}

/// The shared power bar: a pill that empties left to right with the seconds above it.
fn draw_timer_bar(fonts: &Fonts, feet: Vec2, frac: f32, col: Color, left: Option<f32>) {
    let bar = power_bar_rect(feet);
    render::pill(bar, pal::with_alpha(pal::CARD, 0.9), Some((pal::INK, 2.0)));
    let k = frac.clamp(0.0, 1.0);
    if k > 0.02 {
        let fill = Rect::new(bar.x + 2.0, bar.y + 2.0, (bar.w - 4.0) * k, bar.h - 4.0);
        render::pill(fill, col, None);
    }
    if let Some(left) = left {
        let txt = format!("{:.1}s", left.max(0.0));
        render::draw_text(
            &fonts.bold,
            &txt,
            10.0,
            v2(bar.x + bar.w / 2.0, bar.y - 12.0),
            pal::INK,
            Align::Center,
            Some((pal::with_alpha(pal::WHITE, 0.85), 1.5)),
        );
    }
}

pub fn platform_look(p: &Platform) -> PlatformLook {
    match p.kind {
        PlatformKind::Regular => PlatformLook::SketchPad,
        PlatformKind::Moving if p.vertical => PlatformLook::Lift { up: p.dir < 0.0 },
        PlatformKind::Moving => PlatformLook::Conveyor { dir: p.dir },
        PlatformKind::BreakImmediately => PlatformLook::CopiumGlass {
            shatter: p
                .shatter
                .map_or(0.0, |t| (t / SHATTER_TIME).clamp(0.01, 1.0)),
        },
        PlatformKind::BreakAfterUse => PlatformLook::GhostPing {
            bounces_left: p.bounces_left,
            vanish: p.vanish.map_or(0.0, |t| (t / VANISH_TIME).clamp(0.01, 1.0)),
        },
        PlatformKind::Bumper => PlatformLook::Zipline,
    }
}

fn draw_platform(p: &Platform, g: &GameState, time: f32) {
    let (skin, cam_top) = (g.loadout.skin, g.cam_top);
    let c = p.center() - v2(0.0, cam_top);
    if !visible(c.y) {
        return;
    }
    if p.vertical {
        draw_rail(p, cam_top);
    }
    let alpha = p.alpha();
    if alpha <= 0.0 {
        return;
    }
    render::draw_platform_faded(platform_look(p), skin, c, PAD_W, time, alpha);
    if let (Some(s), Some(sx)) = (p.spring, p.spring_x()) {
        let look = PlatformLook::HopBoo {
            stretch: s.stretch(),
        };
        render::draw_platform_faded(look, skin, v2(sx, p.y - cam_top), PAD_W, time, alpha);
    }
    if let Some(kx) = p.spike_x() {
        draw_spikes(v2(kx, p.y - cam_top), alpha);
    }
}

/// Dashed track an up/down mover rides, from the top of its sweep to its base.
fn draw_rail(p: &Platform, cam_top: f32) {
    let top = p.base_y - platforms::VERTICAL_TRAVEL - cam_top + PAD_H / 2.0;
    let bottom = p.base_y - cam_top + PAD_H / 2.0;
    let mut m = Mesh::new();
    let col = pal::with_alpha(pal::MUTED, 0.5);
    let mut y = top;
    while y < bottom {
        let end = (y + 10.0).min(bottom);
        m.rect(Rect::new(p.x - 1.5, y, 3.0, end - y), col);
        y += 18.0;
    }
    for ey in [top, bottom] {
        m.disc(v2(p.x, ey), 4.0, col);
    }
    m.draw();
}

/// A row of steel spikes standing on a pad top at `base` (center x, pad top y), on a
/// red danger strip.
fn draw_spikes(base: Vec2, alpha: f32) {
    let mut m = Mesh::new();
    let n = 4;
    let w = platforms::SPIKE_W / n as f32;
    let left = base.x - platforms::SPIKE_W / 2.0;
    let ink = pal::with_alpha(pal::INK, alpha);
    let light = pal::with_alpha(rgb(0xE2E8F0), alpha);
    let dark = pal::with_alpha(rgb(0x64748B), alpha);
    for i in 0..n {
        let x0 = left + i as f32 * w;
        let tip = v2(x0 + w / 2.0, base.y - platforms::SPIKE_H);
        m.poly(
            &[
                v2(x0 - 1.5, base.y + 1.0),
                tip + v2(0.0, -2.5),
                v2(x0 + w + 1.5, base.y + 1.0),
            ],
            ink,
        );
        let mid = v2(tip.x, base.y - 0.5);
        m.poly(&[v2(x0 + 1.0, base.y - 0.5), tip, mid], light);
        m.poly(&[mid, tip, v2(x0 + w - 1.0, base.y - 0.5)], dark);
    }
    let strip = Rect::new(left - 2.0, base.y - 2.0, platforms::SPIKE_W + 4.0, 4.0);
    m.rect(strip, ink);
    m.rect(
        Rect::new(strip.x + 1.0, strip.y + 1.0, strip.w - 2.0, strip.h - 2.0),
        pal::with_alpha(pal::DANGER, alpha),
    );
    m.draw();
}

fn outlined(m: &mut Mesh, pts: &[Vec2], fill: Color) {
    m.poly(pts, fill);
    m.stroke(pts, 2.0, pal::INK, true);
}

fn draw_power_up(p: &PowerUp, cam_top: f32, time: f32) {
    let c = p.center(time) - v2(0.0, cam_top);
    if !visible(c.y) {
        return;
    }
    match p.kind {
        PowerUpKind::LastSpurt => {
            let mut m = Mesh::new();
            let wing = [
                v2(-4.0, -6.0),
                v2(-15.0, -12.0),
                v2(-12.0, -6.0),
                v2(-5.0, 0.0),
            ];
            let leg = [v2(-5.0, -11.0), v2(4.0, -11.0), v2(4.0, 2.0), v2(-5.0, 2.0)];
            let foot = [
                v2(-5.0, 1.0),
                v2(7.0, 1.0),
                v2(11.0, 4.0),
                v2(11.0, 8.0),
                v2(-5.0, 8.0),
            ];
            let sole = [v2(-6.0, 8.0), v2(12.0, 8.0), v2(12.0, 11.0), v2(-6.0, 11.0)];
            let at = |pts: &[Vec2]| pts.iter().map(|q| c + *q).collect::<Vec<_>>();
            outlined(&mut m, &at(&wing), pal::GOLD);
            outlined(&mut m, &at(&leg), pal::RED);
            outlined(&mut m, &at(&foot), pal::RED);
            outlined(&mut m, &at(&sole), pal::WHITE);
            m.draw();
        }
        PowerUpKind::StudentHalo => {
            let mut m = Mesh::new();
            let spin = time * 220.0;
            for (r, col, w) in [(12.0, pal::CYAN, 3.0), (7.0, pal::CYAN_LIGHT, 2.0)] {
                let pts = ellipse_pts(c, r, r * 0.45, spin, 24);
                m.stroke(&pts, w + 2.0, pal::INK, true);
                m.stroke(&pts, w, col, true);
            }
            m.draw();
        }
        PowerUpKind::Shield => {
            render::circle(c, 13.0, pal::with_alpha(pal::SILVER_LIGHT, 0.5), None);
            render::icons::shield(c, 26.0, pal::SILVER);
        }
        PowerUpKind::EnergyDrink => {
            let mut m = Mesh::new();
            let can = Rect::new(c.x - 7.0, c.y - 12.0, 14.0, 24.0);
            m.poly(&rounded_rect_pts(can, 3.0), pal::LIME);
            m.stroke(&rounded_rect_pts(can, 3.0), 2.0, pal::INK, true);
            m.rect(
                Rect::new(can.x + 1.0, can.y + 2.0, can.w - 2.0, 3.0),
                pal::SILVER,
            );
            m.rect(
                Rect::new(can.x + 1.0, can.y + can.h - 5.0, can.w - 2.0, 3.0),
                pal::SILVER,
            );
            let bolt = [
                c + v2(1.5, -7.0),
                c + v2(-4.0, 1.0),
                c + v2(0.0, 1.0),
                c + v2(-1.5, 7.0),
                c + v2(4.0, -1.0),
                c + v2(0.0, -1.0),
            ];
            m.poly(&bolt[..3], pal::INK);
            m.poly(&[bolt[3], bolt[4], bolt[5]], pal::INK);
            m.poly(&[bolt[0], bolt[2], bolt[5]], pal::INK);
            m.draw();
        }
        PowerUpKind::GoddessHalo => {
            let mut m = Mesh::new();
            wings(&mut m, c + v2(0.0, 4.0), 0.8, time);
            let spin = time * 160.0;
            for (r, col, w) in [(13.0, pal::GOLD, 3.0), (8.0, pal::GOLD_LIGHT, 2.0)] {
                let pts = ellipse_pts(c, r, r * 0.45, spin, 24);
                m.stroke(&pts, w + 2.0, pal::INK, true);
                m.stroke(&pts, w, col, true);
            }
            m.draw();
        }
    }
}

/// Two white feathered wings spread from `c`, flapping with `time`.
fn wings(m: &mut Mesh, c: Vec2, scale: f32, time: f32) {
    let flap = (time * 9.0).sin() * 0.25;
    for side in [-1.0_f32, 1.0] {
        let p = |x: f32, y: f32| c + v2(side * x * scale, (y + flap * x) * scale);
        let wing = [
            p(4.0, -2.0),
            p(16.0, -12.0),
            p(24.0, -10.0),
            p(20.0, -4.0),
            p(23.0, 0.0),
            p(15.0, 3.0),
            p(6.0, 3.0),
        ];
        m.poly(&[wing[0], wing[1], wing[2], wing[3]], pal::INK);
        m.poly(&[wing[0], wing[3], wing[4], wing[5], wing[6]], pal::INK);
        let inner: Vec<Vec2> = wing.iter().map(|q| c + (*q - c) * 0.86).collect();
        m.poly(&[inner[0], inner[1], inner[2], inner[3]], pal::WHITE);
        m.poly(
            &[inner[0], inner[3], inner[4], inner[5], inner[6]],
            pal::WHITE,
        );
    }
}

fn draw_enemy(e: &Enemy, cam_top: f32) {
    let c = e.center() - v2(0.0, cam_top);
    if !visible(c.y) {
        return;
    }
    let mut m = Mesh::new();
    match e.kind {
        // nod: Tensura (Rimuru's slime form)
        EnemyKind::Slime | EnemyKind::WingedSlime => {
            let winged = e.kind == EnemyKind::WingedSlime;
            if winged {
                wings(&mut m, c + v2(0.0, -2.0), 0.95, e.t);
            }
            let (fill, base) = if winged {
                (rgb(0xC084FC), rgb(0x9333EA))
            } else {
                (rgb(0xF87171), rgb(0xDC2626))
            };
            let body = slime_drop(c);
            m.fan(&body, fill);
            m.ellipse(c + v2(0.0, 10.0), 14.0, 3.0, base);
            m.stroke(&body, 2.0, pal::INK, true);
            m.ellipse(
                c + v2(-13.0, 2.0),
                2.6,
                1.8,
                pal::with_alpha(pal::WHITE, 0.75),
            );
            m.disc(c + v2(-3.5, -7.5), 1.4, pal::with_alpha(pal::WHITE, 0.75));
            for s in [-1.0, 1.0] {
                let eye = [
                    c + v2(2.0 * s, 4.5),
                    c + v2(9.0 * s, 0.5),
                    c + v2(8.0 * s, 4.5),
                ];
                m.poly(&eye, pal::EYE);
                m.segment(c + v2(1.0 * s, 1.5), c + v2(9.5 * s, -2.5), 1.6, pal::EYE);
                m.disc(c + v2(6.5 * s, 3.4), 0.8, pal::WHITE);
            }
        }
        EnemyKind::Cloud => {
            let puffs = [
                (v2(-14.0, 4.0), 10.0),
                (v2(14.0, 4.0), 10.0),
                (v2(0.0, -3.0), 13.0),
            ];
            for (o, r) in puffs {
                m.disc(c + o, r + 2.0, pal::INK);
            }
            m.rect(Rect::new(c.x - 14.0, c.y + 4.0, 28.0, 10.0 + 2.0), pal::INK);
            for (o, r) in puffs {
                m.disc(c + o, r, rgb(0x64748B));
            }
            m.rect(Rect::new(c.x - 14.0, c.y + 2.0, 28.0, 10.0), rgb(0x64748B));
            let brow = rgb(0x1E293B);
            m.segment(c + v2(-10.0, -3.0), c + v2(-3.0, 0.0), 2.0, brow);
            m.segment(c + v2(10.0, -3.0), c + v2(3.0, 0.0), 2.0, brow);
            m.disc(c + v2(-6.0, 4.0), 1.6, brow);
            m.disc(c + v2(6.0, 4.0), 1.6, brow);
            let drip = (e.t * 3.0).sin() * 2.0;
            for (x, y) in [(-8.0, 19.0 + drip), (8.0, 21.0 - drip)] {
                let d = c + v2(x, y);
                let tear = [
                    d + v2(0.0, -4.0),
                    d + v2(2.5, 1.0),
                    d + v2(0.0, 3.0),
                    d + v2(-2.5, 1.0),
                ];
                m.poly(&tear, rgb(0x38BDF8));
            }
        }
    }
    if e.knock.is_some() {
        let xf = Affine::rotate_about(e.spin(), c);
        m.transform(&xf);
    }
    m.draw();
}

/// Teardrop outline: wide flat-bottomed base, sides tapering to a soft point on top.
fn slime_drop(c: Vec2) -> Vec<Vec2> {
    const SIDE: [Vec2; 3] = [v2(-14.2, -5.0), v2(-4.0, -9.0), v2(0.0, -15.0)];
    let mut pts = arc_pts(c + v2(0.0, 5.0), 19.0, 9.0, -0.25, PI + 0.25, 16);
    let p0 = pts[pts.len() - 1] - c;
    let cubic = |t: f32| {
        let u = 1.0 - t;
        p0 * (u * u * u)
            + SIDE[0] * (3.0 * u * u * t)
            + SIDE[1] * (3.0 * u * t * t)
            + SIDE[2] * (t * t * t)
    };
    for i in 1..=6 {
        pts.push(c + cubic(i as f32 / 6.0));
    }
    for i in (1..6).rev() {
        let q = cubic(i as f32 / 6.0);
        pts.push(c + v2(-q.x, q.y));
    }
    pts
}

fn draw_player(g: &GameState, dx: f32) {
    let p = &g.player;
    let (entrance_dy, entrance_alpha) = g.entrance();
    if entrance_alpha <= 0.0 {
        return;
    }
    let feet = v2(p.pos.x + dx, p.pos.y - g.cam_top - entrance_dy);
    let body = feet + v2(0.0, -23.0);
    let star = g.superstar > 0.0;
    let mut m = Mesh::new();
    if star {
        // Superstar halo (DESIGN §2.4): pulsing gold glow layers behind the sprite and a
        // bright double ring well outside the shield's 24 px aura.
        let pulse = 0.5 + 0.5 * (g.time * 6.0).sin();
        m.disc(body, 36.0 + 4.0 * pulse, pal::with_alpha(pal::GOLD, 0.10));
        m.disc(
            body,
            30.0 + 3.0 * pulse,
            pal::with_alpha(pal::GOLD_LIGHT, 0.16),
        );
        m.disc(body, 25.0, pal::with_alpha(pal::WHITE, 0.10));
        let ring = ellipse_pts(body, 31.0 + 2.0 * pulse, 31.0 + 2.0 * pulse, 0.0, 32);
        m.stroke(&ring, 2.5, pal::with_alpha(pal::GOLD_LIGHT, 0.75), true);
        let inner = ellipse_pts(body, 27.0, 27.0, 0.0, 32);
        m.stroke(&inner, 1.5, pal::with_alpha(pal::WHITE, 0.55), true);
    }
    if p.shield {
        let pulse = 1.0 + (g.time * 5.0).sin() * 0.04;
        m.disc(body, 24.0 * pulse, pal::with_alpha(pal::GOLD_LIGHT, 0.22));
        let ring = ellipse_pts(body, 24.0 * pulse, 24.0 * pulse, 0.0, 32);
        m.stroke(&ring, 2.0, pal::with_alpha(pal::GOLD, 0.85), true);
    }
    m.draw();
    let alpha = if p.invuln > 0.0 && ((g.time * 16.0) as i32) % 2 == 0 {
        0.35
    } else {
        1.0
    };
    let death = g.death_pose();
    let pose = Pose {
        feet,
        scale: if death.is_some() { Vec2::ONE } else { p.scale },
        facing: p.facing,
        time: g.time,
        rising: death.is_none() && p.vel.y < 0.0,
        alpha: if death.is_some() {
            1.0
        } else {
            alpha * entrance_alpha
        },
        rotation: death.map_or_else(|| p.rotation(), |d| d.rotation),
        flail: death.and_then(|d| d.flail),
        gray: death.is_some_and(|d| d.gray),
    };
    render::draw_character_outfit(g.loadout.character, g.loadout.hat, g.loadout.outfit, &pose);
    if star {
        // Tint pass: soft gold shine on the torso only, kept below the eye zone
        // (DESIGN-ROSTER §0.1: y in -29.5..-23 relative to the feet) so the face reads.
        let pulse = 0.5 + 0.5 * (g.time * 6.0).sin();
        let mut shine = Mesh::new();
        shine.ellipse(
            feet + v2(0.0, -11.0),
            12.0,
            8.0,
            pal::with_alpha(pal::GOLD_LIGHT, 0.16 + 0.10 * pulse),
        );
        shine.ellipse(
            feet + v2(0.0, -35.0),
            9.5,
            2.5,
            pal::with_alpha(pal::GOLD_LIGHT, 0.14),
        );
        shine.draw();
    }
    let Some(power) = p.power else {
        return;
    };
    let mut fx = Mesh::new();
    match power.kind {
        Flight::StudentHalo => {
            let c = feet + v2(0.0, -54.0);
            for (r, col) in [(12.0, pal::CYAN), (7.0, pal::CYAN_LIGHT)] {
                let pts = ellipse_pts(c, r, r * 0.35, (g.time * 6.0).sin() * 12.0, 24);
                fx.stroke(&pts, 2.5, col, true);
            }
        }
        Flight::GoddessHalo => {
            wings(&mut fx, feet + v2(0.0, -24.0), 1.3, g.time);
            let c = feet + v2(0.0, -56.0);
            for (r, col) in [(15.0, pal::GOLD), (9.0, pal::GOLD_LIGHT)] {
                let pts = ellipse_pts(c, r, r * 0.35, (g.time * 5.0).sin() * 10.0, 24);
                fx.stroke(&pts, 4.5, pal::INK, true);
                fx.stroke(&pts, 3.0, col, true);
            }
        }
        Flight::LastSpurt => {
            for s in [-1.0_f32, 1.0] {
                let f = feet + v2(s * 6.0, 0.0);
                let boot = [
                    f + v2(-4.0, -6.0),
                    f + v2(4.0, -6.0),
                    f + v2(5.0, 1.0),
                    f + v2(-4.0, 1.0),
                ];
                fx.poly(&boot, pal::RED);
                fx.rect(Rect::new(f.x - 4.0, f.y + 1.0, 9.0, 2.0), pal::WHITE);
                let wing = [f + v2(-3.0, -5.0), f + v2(-9.0, -9.0), f + v2(-6.0, -2.0)];
                fx.poly(&wing, pal::GOLD);
            }
        }
    }
    fx.draw();
}

/// Stage transition overlay: the negative bubble out of the player and back, then the
/// stage title in the middle of the screen.
pub fn draw_shift(g: &GameState, fonts: &Fonts) {
    let Some(shift) = g.shift() else {
        return;
    };
    let screen = Rect::new(0.0, 0.0, render::LOGICAL_W, render::LOGICAL_H);
    let c = g.player.center() - v2(0.0, g.cam_top);
    let far = [
        v2(0.0, 0.0),
        v2(screen.w, 0.0),
        v2(0.0, screen.h),
        v2(screen.w, screen.h),
    ]
    .iter()
    .map(|q| (*q - c).length())
    .fold(0.0, f32::max);
    let r = shift.bubble() * (far + 20.0);
    if shift.holds() && r > 0.5 {
        render::invert::draw_inverted_disc(c, r, screen);
    }
    let a = shift.title_alpha();
    if a <= 0.0 {
        return;
    }
    let since = shift.t - super::stages::TITLE_AT_S;
    let pop = (since * 4.0).clamp(0.0, 1.0);
    let zoom = 1.4 - 0.4 * (1.0 - (1.0 - pop).powi(3));
    let mid = v2(screen.w / 2.0, screen.h * 0.42);
    let title = shift.to.title();
    let size = if title.len() > 8 { 58.0 } else { 72.0 };
    for (off, col) in [
        (v2(4.0, 5.0), pal::with_alpha(pal::INK, 0.85 * a)),
        (v2(0.0, 0.0), pal::with_alpha(rainbow_hue(g.time), a)),
    ] {
        render::draw_display(&fonts.bold, title, size, zoom, mid + off, col, -3.0);
    }
    if let Some(sub) = shift.to.subtitle() {
        let at = mid + v2(0.0, size * 0.85);
        render::draw_display(
            &fonts.bold,
            sub,
            30.0,
            zoom,
            at + v2(2.0, 3.0),
            pal::with_alpha(pal::INK, 0.85 * a),
            -3.0,
        );
        render::draw_display(
            &fonts.bold,
            sub,
            30.0,
            zoom,
            at,
            pal::with_alpha(pal::WHITE, a),
            -3.0,
        );
    }
}

fn rainbow_hue(t: f32) -> Color {
    const HUES: [u32; 4] = [0xFF2D55, 0xFACC15, 0x30D158, 0x0A84FF];
    let x = t * 1.2;
    let i = x.floor().rem_euclid(HUES.len() as f32) as usize;
    pal::lerp(rgb(HUES[i]), rgb(HUES[(i + 1) % HUES.len()]), x - x.floor())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_bar_sits_above_the_character() {
        let feet = v2(240.0, 500.0);
        let bar = power_bar_rect(feet);
        assert!(bar.bottom() < feet.y - 46.0, "must clear the head and hats");
        assert_eq!(bar.center().x, feet.x);
        // Halo rings reach y - 66; the bar and its timer label stay above them.
        assert!(bar.y - 12.0 < feet.y - 66.0);
    }

    #[test]
    fn power_bar_stays_inside_the_wrapped_playfield() {
        for x in [0.0, 480.0, -8.0, 488.0] {
            let bar = power_bar_rect(v2(x, 200.0));
            assert!(bar.x >= 0.0, "{x} -> {bar:?}");
            assert!(bar.right() <= crate::render::LOGICAL_W, "{x} -> {bar:?}");
        }
    }
}
