//! Drawing of the playfield: platforms, pickups, enemies, pellets and the player.

use std::f32::consts::PI;

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use super::GameState;
use super::entities::{Enemy, EnemyKind, Pellet, Pickup, PickupKind};
use super::platforms::{GHOST_VANISH, PAD_W, Platform, PlatformKind, SHATTER_TIME};
use super::player::Flight;
use crate::render::palette::{self as pal, rgb};
use crate::render::shapes::{Affine, Mesh, arc_pts, ellipse_pts, v2};
use crate::render::{self, Align, Fonts, PlatformLook, Pose};

const ON_SCREEN_MARGIN: f32 = 60.0;

fn visible(screen_y: f32) -> bool {
    (-ON_SCREEN_MARGIN..800.0 + ON_SCREEN_MARGIN).contains(&screen_y)
}

pub fn draw_world(g: &GameState, fonts: &Fonts) {
    render::draw_background_id(g.cam_top, g.height_m() as f32, g.time, g.loadout.background);
    super::danmaku::draw(&g.chat, fonts);
    for p in &g.platforms {
        draw_platform(p, g.loadout.skin, g.cam_top, g.time);
    }
    for p in &g.pickups {
        draw_pickup(p, g.cam_top, g.time, fonts);
    }
    let pumpkins = g.perk == crate::content::Perk::CostumeParty;
    for e in &g.enemies {
        draw_enemy(e, g.cam_top, fonts, pumpkins);
    }
    g.particles.draw_trail(g.cam_top, g.loadout.trail);
    draw_player(g, 0.0);
    if let Some(dx) = g.player.ghost_offset() {
        draw_player(g, dx);
    }
    for p in &g.pellets {
        draw_pellet(p, g.cam_top);
    }
    g.particles.draw(g.cam_top, fonts);
}

pub fn platform_look(p: &Platform) -> PlatformLook {
    match p.kind {
        PlatformKind::Normal => PlatformLook::SketchPad,
        PlatformKind::Moving => PlatformLook::Conveyor { dir: p.dir },
        PlatformKind::Breakable => PlatformLook::CopiumGlass {
            shatter: p
                .shatter
                .map_or(0.0, |t| (t / SHATTER_TIME).clamp(0.01, 1.0)),
        },
        PlatformKind::Ghost => PlatformLook::GhostPing {
            bounces_left: p.bounces_left,
            vanish: p
                .vanish
                .map_or(0.0, |t| (t / GHOST_VANISH).clamp(0.01, 1.0)),
        },
        PlatformKind::Zipline => PlatformLook::Zipline,
    }
}

fn draw_platform(p: &Platform, skin: &str, cam_top: f32, time: f32) {
    let c = p.center() - v2(0.0, cam_top);
    if !visible(c.y) {
        return;
    }
    render::draw_platform(platform_look(p), skin, c, PAD_W, time);
    if let (Some(s), Some(sx)) = (p.spring, p.spring_x()) {
        let look = PlatformLook::HopBoo {
            stretch: s.stretch(),
        };
        render::draw_platform(look, skin, v2(sx, p.y - cam_top), PAD_W, time);
    }
}

fn outlined(m: &mut Mesh, pts: &[Vec2], fill: Color) {
    m.poly(pts, fill);
    m.stroke(pts, 2.0, pal::INK, true);
}

fn draw_pickup(p: &Pickup, cam_top: f32, time: f32, fonts: &Fonts) {
    let c = p.center(time) - v2(0.0, cam_top);
    if !visible(c.y) {
        return;
    }
    match p.kind {
        PickupKind::Shard => render::shard_icon(c, 16.0),
        PickupKind::Spurt => {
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
        PickupKind::Halo => {
            let mut m = Mesh::new();
            let spin = time * 220.0;
            for (r, col, w) in [(12.0, pal::CYAN, 3.0), (7.0, pal::CYAN_LIGHT, 2.0)] {
                let pts = ellipse_pts(c, r, r * 0.45, spin, 24);
                m.stroke(&pts, w + 2.0, pal::INK, true);
                m.stroke(&pts, w, col, true);
            }
            m.draw();
        }
        PickupKind::Shield => {
            render::circle(c, 12.0, pal::with_alpha(pal::GOLD_LIGHT, 0.4), None);
            let mut m = Mesh::new();
            let pts = ellipse_pts(c, 12.0, 12.0, 0.0, 28);
            m.stroke(&pts, 4.0, pal::INK, true);
            m.stroke(&pts, 2.5, pal::GOLD, true);
            m.draw();
            render::draw_text(
                &fonts.bold,
                "$",
                12.0,
                c - v2(0.0, 4.5),
                rgb(0xA16207),
                Align::Center,
                None,
            );
        }
    }
}

fn draw_enemy(e: &Enemy, cam_top: f32, fonts: &Fonts, pumpkin_hat: bool) {
    let c = e.center() - v2(0.0, cam_top);
    if !visible(c.y) {
        return;
    }
    let mut m = Mesh::new();
    match e.kind {
        EnemyKind::Slime => {
            let base = c + v2(0.0, 14.0);
            let dome = arc_pts(base, 19.0, 28.0, PI, 2.0 * PI, 18);
            outlined(&mut m, &dome, rgb(0x7C3AED));
            m.ellipse(c + v2(-7.0, -6.0), 5.0, 3.0, rgb(0xA78BFA));
            for (x, s) in [(-7.0, 1.0), (7.0, -1.0)] {
                let e0 = c + v2(x - 3.0 * s, -1.0);
                let e1 = c + v2(x + 2.0 * s, 1.5);
                let e2 = c + v2(x - 3.0 * s, 4.0);
                m.stroke(&[e0, e1, e2], 1.8, pal::EYE, false);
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
        EnemyKind::Lag => {
            let col = if e.flash > 0.0 {
                pal::WHITE
            } else {
                pal::DANGER
            };
            let rot = e.spin().to_radians();
            for i in 0..3 {
                let a0 = rot + i as f32 * 2.0 * PI / 3.0;
                let arc = arc_pts(c, 14.0, 14.0, a0, a0 + 1.45, 10);
                m.stroke(&arc, 8.0, pal::INK, false);
                m.stroke(&arc, 5.0, col, false);
            }
            m.disc(c, 4.0, pal::EYE);
        }
    }
    if e.knock.is_some() {
        let xf = Affine::rotate_about(e.spin(), c);
        m.transform(&xf);
    }
    m.draw();
    if pumpkin_hat && e.knock.is_none() {
        draw_pumpkin_hat(&mut Mesh::new(), c, e.kind);
    }
    if e.kind == EnemyKind::Slime && e.knock.is_none() {
        render::draw_text(
            &fonts.bold,
            "DEF",
            7.0,
            c + v2(0.0, 6.0),
            pal::WHITE,
            Align::Center,
            None,
        );
    }
}

/// Costume Party: a 10 x 6 px pumpkin with a stem on top of each enemy.
fn draw_pumpkin_hat(m: &mut Mesh, c: Vec2, kind: EnemyKind) {
    let top = match kind {
        EnemyKind::Slime => c.y - 20.0,
        EnemyKind::Cloud => c.y - 16.0,
        EnemyKind::Lag => c.y - 17.0,
    };
    let p = v2(c.x, top);
    m.ellipse(p, 5.0, 3.0, rgb(0xF97316));
    m.stroke(&ellipse_pts(p, 5.0, 3.0, 0.0, 16), 2.0, pal::INK, true);
    m.rect(Rect::new(p.x - 1.0, p.y - 4.5, 2.0, 2.5), rgb(0x15803D));
    m.draw();
}

fn draw_pellet(p: &Pellet, cam_top: f32) {
    let c = p.pos - v2(0.0, cam_top);
    let xf = Affine::rotate_about(p.angle(), Vec2::ZERO);
    let at = |pts: [Vec2; 4]| pts.map(|q| c + xf.apply(q));
    let outer = at([v2(0.0, -7.0), v2(5.0, 0.0), v2(0.0, 7.0), v2(-5.0, 0.0)]);
    let core = at([v2(0.0, -3.5), v2(2.2, 0.0), v2(0.0, 3.5), v2(-2.2, 0.0)]);
    let mut m = Mesh::new();
    m.disc(c, 9.0, pal::with_alpha(pal::DANGER, 0.25));
    outlined(&mut m, &outer, pal::DANGER);
    m.poly(&core, rgb(0xFFF1F2));
    m.draw();
}

fn draw_player(g: &GameState, dx: f32) {
    let p = &g.player;
    let feet = v2(p.pos.x + dx, p.pos.y - g.cam_top);
    let body = feet + v2(0.0, -23.0);
    let mut m = Mesh::new();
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
    let pose = Pose {
        feet,
        scale: p.scale,
        facing: p.facing,
        time: g.time,
        rising: p.vel.y < 0.0,
        alpha,
        rotation: p.rotation(),
    };
    render::draw_character(g.loadout.character, g.loadout.hat, &pose);
    let Some(power) = p.power else {
        return;
    };
    let mut fx = Mesh::new();
    match power.kind {
        Flight::Halo => {
            let c = feet + v2(0.0, -54.0);
            for (r, col) in [(12.0, pal::CYAN), (7.0, pal::CYAN_LIGHT)] {
                let pts = ellipse_pts(c, r, r * 0.35, (g.time * 6.0).sin() * 12.0, 24);
                fx.stroke(&pts, 2.5, col, true);
            }
        }
        Flight::Spurt => {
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
