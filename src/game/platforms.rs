//! Platforms and the guaranteed-solvable generator (DESIGN §2.3, §2.6). Pure logic.

use std::collections::VecDeque;

use macroquad::math::Vec2;

use super::entities::{Enemy, EnemyKind, Pickup, PickupKind};
use super::events::EventKind;
use super::player::{DT, GRAVITY};
use crate::rng::Rng;

pub const FLOOR_Y: f32 = 740.0;
pub const START_PAD_Y: f32 = 660.0;
pub const PAD_W: f32 = 72.0;
pub const PAD_H: f32 = 14.0;
pub const ZIPLINE_H: f32 = 16.0;
pub const SPRING_H: f32 = 14.0;
/// Spring landing half-width (20 px pod plus a little forgiveness).
pub const SPRING_HALF_W: f32 = 12.0;
pub const SPRING_ANIM: f32 = 0.30;
pub const MOVE_MIN_X: f32 = 16.0 + PAD_W / 2.0;
pub const MOVE_MAX_X: f32 = 464.0 - PAD_W / 2.0;
pub const STATIC_MIN_X: f32 = 44.0;
pub const STATIC_MAX_X: f32 = 436.0;
/// DESIGN §2.6: never above 136 (and §10 hard cap 138).
pub const MAX_GAP: f32 = 136.0;
pub const GHOST_VANISH: f32 = 0.20;
pub const SHATTER_TIME: f32 = 0.6;
/// Pads are generated this far above the camera top. Must exceed `ENEMY_BAND + 80`
/// by a margin: an enemy band rolls ~`ENEMY_BAND + 80` px below the pad frontier,
/// so with a smaller GEN_AHEAD the band would land inside the visible screen and
/// enemies would pop in mid-screen instead of scrolling in from the top like pads.
pub const GEN_AHEAD: f32 = 620.0;
pub const ENEMY_MIN_M: f32 = 350.0;
pub const ENEMY_BAND: f32 = 420.0;
pub const LAG_MIN_M: f32 = 1200.0;
/// DESIGN §2.5: a Lag Spike keeps this much horizontal clearance from the pads it sits
/// between, so the guaranteed path is always dodgeable.
pub const LAG_CLEAR_X: f32 = 56.0;
/// Vertical reach of that check: `MAX_GAP` plus a Lag Spike's and a pad's half heights.
pub const LAG_CLEAR_Y: f32 = 160.0;
/// Horizontal span of one full wrap (player wraps -16 <-> 496).
pub const WRAP_SPAN: f32 = 512.0;
/// Wrap Loop event: path gaps are forced at least this large so the horizontal reach
/// stays under half a wrap and every jump genuinely requires the screen wrap.
pub const LOOP_MIN_GAP: f32 = 124.0;
/// Enemy Swarm event: enemies per 420 px band instead of the usual single roll.
pub const SWARM_PER_BAND: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformKind {
    Normal,
    Moving,
    Breakable,
    Ghost,
    Zipline,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// x offset from the pad center.
    pub offset: f32,
    /// Seconds since last launch (>= SPRING_ANIM = at rest).
    pub anim: f32,
}

impl Spring {
    /// Visual stretch for `PlatformLook::HopBoo` (1 stretched, negative compressed).
    pub fn stretch(&self) -> f32 {
        if self.anim >= SPRING_ANIM {
            return 0.0;
        }
        let k = self.anim / SPRING_ANIM;
        (1.0 - k) * (k * std::f32::consts::TAU).cos()
    }
}

/// `x` = center, `y` = top surface (world space, y grows downward).
#[derive(Clone, Debug)]
pub struct Platform {
    pub x: f32,
    pub y: f32,
    pub kind: PlatformKind,
    pub speed: f32,
    pub dir: f32,
    /// Part of the guaranteed-reachable path (never breakable).
    pub guaranteed: bool,
    pub spring: Option<Spring>,
    pub bounces_left: u8,
    pub vanish: Option<f32>,
    pub shatter: Option<f32>,
    /// Landed on at least once this run (fresh-pad streak, docs/chat-triggers.md).
    pub used: bool,
    /// Glass Gauntlet event pads: bounce once like a normal pad, then shatter.
    pub bounce_then_break: bool,
}

impl Platform {
    pub fn new(kind: PlatformKind, x: f32, y: f32) -> Self {
        Platform {
            x,
            y,
            kind,
            speed: 0.0,
            dir: 1.0,
            guaranteed: kind != PlatformKind::Breakable,
            spring: None,
            bounces_left: 1,
            vanish: None,
            shatter: None,
            used: false,
            bounce_then_break: false,
        }
    }

    pub fn height(&self) -> f32 {
        if self.kind == PlatformKind::Zipline {
            ZIPLINE_H
        } else {
            PAD_H
        }
    }

    pub fn center(&self) -> Vec2 {
        Vec2::new(self.x, self.y + self.height() / 2.0)
    }

    /// Can still be landed on.
    pub fn solid(&self) -> bool {
        self.vanish.is_none() && self.shatter.is_none()
    }

    /// Vanish/shatter animation done: remove.
    pub fn finished(&self) -> bool {
        self.vanish.is_some_and(|t| t >= GHOST_VANISH)
            || self.shatter.is_some_and(|t| t >= SHATTER_TIME)
    }

    pub fn spring_x(&self) -> Option<f32> {
        self.spring.map(|s| self.x + s.offset)
    }

    pub fn update(&mut self) {
        if self.kind == PlatformKind::Moving {
            self.x += self.dir * self.speed * DT;
            if self.x < MOVE_MIN_X {
                self.x = MOVE_MIN_X;
                self.dir = 1.0;
            } else if self.x > MOVE_MAX_X {
                self.x = MOVE_MAX_X;
                self.dir = -1.0;
            }
        }
        if let Some(s) = &mut self.spring {
            s.anim = (s.anim + DT).min(SPRING_ANIM);
        }
        if let Some(t) = &mut self.vanish {
            *t += DT;
        }
        if let Some(t) = &mut self.shatter {
            *t += DT;
        }
    }
}

/// One row of the DESIGN §2.6 difficulty table.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub min_m: f32,
    pub gap: (f32, f32),
    pub normal: f32,
    pub moving: f32,
    pub ghost: f32,
    pub zipline: f32,
    pub speed: f32,
    pub breakable: f32,
    pub spring: f32,
    pub power: f32,
    pub enemy: f32,
}

#[rustfmt::skip]
pub const BANDS: [Band; 5] = [
    Band { min_m: 0.0,    gap: (46.0, 84.0),  normal: 0.90, moving: 0.10, ghost: 0.00, zipline: 0.00, speed: 75.0,  breakable: 0.00, spring: 0.14, power: 0.030, enemy: 0.00 },
    Band { min_m: 300.0,  gap: (58.0, 104.0), normal: 0.60, moving: 0.22, ghost: 0.12, zipline: 0.06, speed: 95.0,  breakable: 0.10, spring: 0.11, power: 0.040, enemy: 0.28 },
    Band { min_m: 800.0,  gap: (72.0, 120.0), normal: 0.38, moving: 0.32, ghost: 0.20, zipline: 0.10, speed: 120.0, breakable: 0.16, spring: 0.09, power: 0.040, enemy: 0.42 },
    Band { min_m: 1800.0, gap: (84.0, 130.0), normal: 0.24, moving: 0.38, ghost: 0.28, zipline: 0.10, speed: 140.0, breakable: 0.20, spring: 0.08, power: 0.035, enemy: 0.55 },
    Band { min_m: 3500.0, gap: (92.0, 136.0), normal: 0.18, moving: 0.44, ghost: 0.30, zipline: 0.08, speed: 155.0, breakable: 0.22, spring: 0.07, power: 0.035, enemy: 0.65 },
];

pub fn band_for(m: f32) -> &'static Band {
    BANDS
        .iter()
        .rev()
        .find(|b| m >= b.min_m)
        .unwrap_or(&BANDS[0])
}

/// Climb height in meters of a world y (10 px = 1 m, floor = 0 m).
pub fn height_m_at(y: f32) -> f32 {
    (FLOOR_Y - y) / 10.0
}

/// Horizontal distance between two pad centers, allowing the screen wrap.
pub fn wrap_dist(a: f32, b: f32) -> f32 {
    let d = (a - b).abs();
    d.min(WRAP_SPAN - d)
}

/// How far sideways the next pad (`gap` px higher) may be from the current one so a
/// normal jump can still reach it: airtime until falling back to its top, at max speed,
/// minus a spin-up allowance, plus hitbox/pad overlap slack.
pub fn max_reach_dx(gap: f32) -> f32 {
    let (vy, speed) = (730.0_f32, 380.0_f32);
    let apex = vy * vy / (2.0 * GRAVITY);
    let fall = (apex - gap).max(0.0);
    let airtime = vy / GRAVITY + (2.0 * fall / GRAVITY).sqrt();
    speed * airtime - 20.0 + 40.0
}

pub struct Spawns<'a> {
    pub platforms: &'a mut Vec<Platform>,
    pub pickups: &'a mut Vec<Pickup>,
    pub enemies: &'a mut Vec<Enemy>,
}

/// Generates upward from `prev_y`: one guaranteed pad per step plus optional extras.
pub struct Generator {
    rng: Rng,
    prev_y: f32,
    /// x of the last static guaranteed pad (`None` after a moving one).
    prev_x: Option<f32>,
    /// Bottom world y of the next 420 px enemy band to roll.
    next_band_bottom: f32,
    recent: VecDeque<Vec2>,
    pub ghost_bounces: u8,
    /// Teaching pads still to place on the first screen (owner request): a one-time
    /// Ghost Ping pad, then a glass decoy, each beside the guaranteed path.
    intro: IntroPads,
    /// Active special event forcing the layout theme (DESIGN §2.7), set by the game.
    event: Option<EventKind>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IntroPads {
    Ghost,
    Glass,
    Done,
}

/// Highest world y (lowest on screen) where each teaching pad may go; both stay well
/// inside the first screen (camera top 0, HUD below y 58).
const INTRO_GHOST_MAX_Y: f32 = 590.0;
const INTRO_GLASS_MAX_Y: f32 = 470.0;
/// Horizontal distance from the path pad, so the teaching pad never overlaps it.
const INTRO_SIDE_DX: f32 = 190.0;

impl Generator {
    pub fn new(seed: u64, ghost_bounces: u8) -> Self {
        let mut recent = VecDeque::new();
        recent.push_back(Vec2::new(240.0, START_PAD_Y + PAD_H / 2.0));
        Generator {
            rng: Rng::new(seed),
            prev_y: START_PAD_Y,
            prev_x: Some(240.0),
            next_band_bottom: FLOOR_Y - ENEMY_MIN_M * 10.0,
            recent,
            ghost_bounces,
            intro: IntroPads::Ghost,
            event: None,
        }
    }

    /// Force (or clear) the special-event layout theme.
    pub fn set_event(&mut self, event: Option<EventKind>) {
        self.event = event;
    }

    /// Starting floor: 5 evenly spaced pads at y = 740 plus one at y = 660 over the spawn.
    pub fn initial_platforms() -> Vec<Platform> {
        let mut v: Vec<Platform> = (0..5)
            .map(|i| Platform::new(PlatformKind::Normal, 48.0 + 96.0 * i as f32, FLOOR_Y))
            .collect();
        v.push(Platform::new(PlatformKind::Normal, 240.0, START_PAD_Y));
        v
    }

    pub fn highest_y(&self) -> f32 {
        self.prev_y
    }

    /// Generate until the highest pad is `GEN_AHEAD` px above the camera top.
    /// While `boost` is true (a flight power-up is active) enemy bands are consumed
    /// but no enemies spawn.
    pub fn fill(&mut self, cam_top: f32, boost: bool, out: &mut Spawns) {
        while self.prev_y > cam_top - GEN_AHEAD {
            self.step(out);
            // Wait until the pads just above the band exist too, for the clearance check.
            // The band lands `ENEMY_BAND + 80` px below the frontier; GEN_AHEAD is large
            // enough that this stays above the camera top, so enemies never spawn on screen.
            while self.prev_y < self.next_band_bottom - ENEMY_BAND - 80.0 {
                self.enemy_band(out, boost);
                self.next_band_bottom -= ENEMY_BAND;
            }
        }
    }

    fn pick_kind(&mut self, band: &Band) -> PlatformKind {
        let r = self.rng.next_f32();
        let mut acc = band.normal;
        if r < acc {
            return PlatformKind::Normal;
        }
        acc += band.moving;
        if r < acc {
            return PlatformKind::Moving;
        }
        acc += band.ghost;
        if r < acc {
            return PlatformKind::Ghost;
        }
        if band.zipline > 0.0 {
            PlatformKind::Zipline
        } else {
            PlatformKind::Normal
        }
    }

    fn pick_x(&mut self, gap: f32) -> f32 {
        let Some(px) = self.prev_x else {
            return self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X);
        };
        let reach = max_reach_dx(gap);
        if self.event == Some(EventKind::LoopGauntlet) {
            // The wrap must be the short way and the direct jump must be out of reach.
            for _ in 0..16 {
                let x = self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X);
                let d = (x - px).abs();
                if d > WRAP_SPAN / 2.0 && wrap_dist(x, px) <= reach {
                    return x;
                }
            }
            let d = (WRAP_SPAN - reach * 0.95).max(WRAP_SPAN / 2.0 + 8.0);
            let dir = if px < 240.0 { 1.0 } else { -1.0 };
            return (px + dir * d).clamp(STATIC_MIN_X, STATIC_MAX_X);
        }
        for _ in 0..12 {
            let x = self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X);
            if wrap_dist(x, px) <= reach {
                return x;
            }
        }
        let dx = self.rng.range_f32(-reach, reach).clamp(-160.0, 160.0);
        (px + dx).clamp(STATIC_MIN_X, STATIC_MAX_X)
    }

    fn step(&mut self, out: &mut Spawns) {
        let band = *band_for(height_m_at(self.prev_y));
        // Wrap Loop forces a big gap so the horizontal reach stays under half a wrap,
        // making the screen wrap genuinely required (LOOP_MIN_GAP derivation in DESIGN §2.7).
        let gap = if self.event == Some(EventKind::LoopGauntlet) {
            self.rng
                .range_f32(LOOP_MIN_GAP, band.gap.1.max(LOOP_MIN_GAP + 4.0))
                .min(MAX_GAP)
        } else {
            self.rng.range_f32(band.gap.0, band.gap.1).min(MAX_GAP)
        };
        let y = self.prev_y - gap;
        let mut kind = self.pick_kind(&band);
        match self.event {
            Some(EventKind::GlassGauntlet) => kind = PlatformKind::Breakable,
            Some(EventKind::MovingGauntlet) => kind = PlatformKind::Moving,
            // Loop pads must be static so the forced wrap placement applies.
            Some(EventKind::LoopGauntlet) => kind = PlatformKind::Normal,
            _ => {}
        }
        let mut p = if kind == PlatformKind::Moving {
            let x = self.rng.range_f32(MOVE_MIN_X, MOVE_MAX_X);
            let mut p = Platform::new(kind, x, y);
            p.speed = band.speed;
            p.dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            p
        } else {
            let x = self.pick_x(gap);
            Platform::new(kind, x, y)
        };
        if kind == PlatformKind::Breakable && self.event == Some(EventKind::GlassGauntlet) {
            p.bounce_then_break = true;
            // Bounces before shattering, so it stays on the guaranteed-solvable path.
            p.guaranteed = true;
        }
        if kind == PlatformKind::Ghost {
            p.bounces_left = self.ghost_bounces;
        }
        let springy = matches!(kind, PlatformKind::Normal | PlatformKind::Moving);
        if springy && self.rng.chance(band.spring) {
            p.spring = Some(Spring {
                offset: self.rng.range_f32(-22.0, 22.0),
                anim: SPRING_ANIM,
            });
        }
        // Power Shower: a power-up on every plain pad plus one extra floating nearby.
        let power_chance = if self.event == Some(EventKind::PowerShower) {
            1.0
        } else {
            band.power
        };
        if kind == PlatformKind::Normal && p.spring.is_none() && self.rng.chance(power_chance) {
            let r = self.rng.next_f32();
            let pk = if r < 0.30 {
                PickupKind::Spurt
            } else if r < 0.65 {
                PickupKind::Halo
            } else {
                PickupKind::Shield
            };
            out.pickups.push(Pickup {
                pos: Vec2::new(p.x, y - PICKUP_LIFT_CENTER),
                kind: pk,
                phase: self.rng.range_f32(0.0, std::f32::consts::TAU),
            });
            if self.event == Some(EventKind::PowerShower) {
                let r = self.rng.next_f32();
                let pk = if r < 0.30 {
                    PickupKind::Spurt
                } else if r < 0.65 {
                    PickupKind::Halo
                } else {
                    PickupKind::Shield
                };
                out.pickups.push(Pickup {
                    pos: Vec2::new(
                        self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X),
                        y - PICKUP_LIFT_CENTER - self.rng.range_f32(30.0, 70.0),
                    ),
                    kind: pk,
                    phase: self.rng.range_f32(0.0, std::f32::consts::TAU),
                });
            }
        }
        // Breakable decoys are the theme of the Glass Gauntlet; other events suppress them.
        let decoys_allowed = !matches!(
            self.event,
            Some(
                EventKind::MovingGauntlet
                    | EventKind::LoopGauntlet
                    | EventKind::MoneyRush
                    | EventKind::EnemySwarm
                    | EventKind::PowerShower
            )
        );
        if decoys_allowed && band.breakable > 0.0 && self.rng.chance(band.breakable) {
            let dy = y + gap * self.rng.range_f32(0.35, 0.65);
            let dx = self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X);
            out.platforms
                .push(Platform::new(PlatformKind::Breakable, dx, dy));
        }
        self.intro_pad(&p, out);
        self.prev_x = (kind != PlatformKind::Moving).then_some(p.x);
        self.prev_y = y;
        self.recent.push_back(p.center());
        if self.recent.len() > 48 {
            self.recent.pop_front();
        }
        out.platforms.push(p);
    }

    /// Off-path extras (not `guaranteed`) at the height of path pad `p`, on the far side.
    fn intro_pad(&mut self, p: &Platform, out: &mut Spawns) {
        let (kind, max_y, next) = match self.intro {
            IntroPads::Ghost => (PlatformKind::Ghost, INTRO_GHOST_MAX_Y, IntroPads::Glass),
            IntroPads::Glass => (PlatformKind::Breakable, INTRO_GLASS_MAX_Y, IntroPads::Done),
            IntroPads::Done => return,
        };
        if p.y > max_y || p.kind == PlatformKind::Moving {
            return;
        }
        let x = if p.x < 240.0 {
            p.x + INTRO_SIDE_DX
        } else {
            p.x - INTRO_SIDE_DX
        };
        let mut pad = Platform::new(kind, x.clamp(STATIC_MIN_X, STATIC_MAX_X), p.y);
        pad.guaranteed = false;
        if kind == PlatformKind::Ghost {
            pad.bounces_left = self.ghost_bounces;
        }
        out.platforms.push(pad);
        self.intro = next;
    }

    fn enemy_band(&mut self, out: &mut Spawns, boost: bool) {
        let bottom = self.next_band_bottom;
        let m = height_m_at(bottom - ENEMY_BAND / 2.0);
        // No enemies while a flight boost is active (owner request): the band is
        // still consumed by the caller, it just spawns nothing.
        if boost || m < ENEMY_MIN_M || !self.rng.chance(band_for(m).enemy) {
            return;
        }
        // Enemy Swarm event: several enemies per band instead of one.
        let count = if self.event == Some(EventKind::EnemySwarm) {
            SWARM_PER_BAND
        } else {
            1
        };
        for _ in 0..count {
            let kind = self.pick_enemy(m);
            let half = kind.size() / 2.0;
            for _ in 0..10 {
                let pos = Vec2::new(
                    self.rng.range_f32(50.0, 430.0),
                    self.rng.range_f32(bottom - ENEMY_BAND, bottom),
                );
                let fair = kind != EnemyKind::Lag || self.lag_clear_of_chain(pos, out.platforms);
                if fair && self.clear_of_path(pos, half) {
                    let phase = self.rng.range_f32(0.0, 3.0);
                    let dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                    out.enemies.push(Enemy::new(kind, pos, phase, dir));
                    break;
                }
            }
        }
    }

    fn pick_enemy(&mut self, m: f32) -> EnemyKind {
        if m < 800.0 {
            return EnemyKind::Slime;
        }
        let r = self.rng.next_f32();
        let lag_ok = m >= LAG_MIN_M;
        if lag_ok && r < 0.22 {
            EnemyKind::Lag
        } else if r < 0.61 {
            EnemyKind::Cloud
        } else {
            EnemyKind::Slime
        }
    }

    /// A Lag Spike may not sit within `LAG_CLEAR_X` of the guaranteed chain at its height.
    /// `fill` has already generated every pad from the floor up past the band, so the live
    /// platform list is the complete chain here.
    fn lag_clear_of_chain(&self, pos: Vec2, platforms: &[Platform]) -> bool {
        platforms.iter().filter(|p| p.guaranteed).all(|p| {
            let c = p.center();
            (pos.y - c.y).abs() > LAG_CLEAR_Y || (pos.x - c.x).abs() >= LAG_CLEAR_X
        })
    }

    /// Keeps at least 30 px between an enemy and every guaranteed pad.
    fn clear_of_path(&self, pos: Vec2, half: Vec2) -> bool {
        self.recent.iter().all(|c| {
            let dx = (pos.x - c.x).abs();
            let dy = (pos.y - c.y).abs();
            dx >= PAD_W / 2.0 + half.x + 30.0 || dy >= PAD_H / 2.0 + half.y + 30.0
        })
    }
}

/// Power-up rest center above its pad top: 18 px gap + half the 28 px hitbox.
const PICKUP_LIFT_CENTER: f32 = super::entities::PICKUP_LIFT + 14.0;

#[cfg(test)]
mod tests {
    use super::*;

    fn generate_full_to(seed: u64, top_m: f32) -> (Vec<Platform>, Vec<Pickup>, Vec<Enemy>) {
        let mut platforms = Generator::initial_platforms();
        let (mut pickups, mut enemies) = (Vec::new(), Vec::new());
        let mut g = Generator::new(seed, 1);
        let mut out = Spawns {
            platforms: &mut platforms,
            pickups: &mut pickups,
            enemies: &mut enemies,
        };
        g.fill(FLOOR_Y - top_m * 10.0, false, &mut out);
        (platforms, pickups, enemies)
    }

    fn generate_to(seed: u64, top_m: f32) -> (Vec<Platform>, Vec<Enemy>) {
        let (platforms, _, enemies) = generate_full_to(seed, top_m);
        (platforms, enemies)
    }

    #[test]
    fn guaranteed_path_never_exceeds_max_gap_over_20km() {
        for seed in [1, 7, 42, 1337, 0xDEAD_BEEF] {
            let (platforms, _) = generate_to(seed, 20_000.0);
            let mut path: Vec<&Platform> = platforms
                .iter()
                .filter(|p| p.guaranteed && p.y < START_PAD_Y)
                .collect();
            path.sort_by(|a, b| b.y.total_cmp(&a.y));
            assert!(height_m_at(path.last().unwrap().y) >= 20_000.0);
            for w in path.windows(2) {
                let gap = w[0].y - w[1].y;
                assert!(gap <= MAX_GAP, "seed {seed}: gap {gap} at y {}", w[1].y);
                if let (PlatformKind::Normal | PlatformKind::Ghost | PlatformKind::Zipline, true) =
                    (w[1].kind, w[0].kind != PlatformKind::Moving && gap > 1.0)
                {
                    assert!(wrap_dist(w[0].x, w[1].x) <= max_reach_dx(gap) + 0.01);
                }
            }
            assert!(
                platforms
                    .iter()
                    .all(|p| !(p.guaranteed && p.kind == PlatformKind::Breakable))
            );
        }
    }

    #[test]
    fn first_screen_always_teaches_a_ghost_pad_and_a_glass_decoy() {
        for seed in 0..200 {
            let (platforms, _) = generate_to(seed, 80.0);
            for kind in [PlatformKind::Ghost, PlatformKind::Breakable] {
                let pad = platforms
                    .iter()
                    .find(|p| p.kind == kind && p.y > 100.0 && p.y <= INTRO_GHOST_MAX_Y)
                    .unwrap_or_else(|| panic!("seed {seed}: no {kind:?} on the first screen"));
                for other in platforms.iter().filter(|o| o.guaranteed) {
                    let clear = (other.y - pad.y).abs() >= PAD_H
                        || other.kind == PlatformKind::Moving
                        || (other.x - pad.x).abs() >= PAD_W + 8.0;
                    assert!(clear, "seed {seed}: {kind:?} overlaps a path pad");
                }
            }
        }
    }

    #[test]
    fn enemies_only_above_350m_and_clear_of_pads() {
        let (platforms, enemies) = generate_to(99, 5000.0);
        assert!(!enemies.is_empty());
        for e in &enemies {
            assert!(height_m_at(e.pos.y) >= ENEMY_MIN_M);
            for p in platforms.iter().filter(|p| p.guaranteed) {
                let c = p.center();
                let half = e.kind.size() / 2.0;
                let far_x = (e.pos.x - c.x).abs() >= PAD_W / 2.0 + half.x + 30.0;
                let far_y = (e.pos.y - c.y).abs() >= PAD_H / 2.0 + half.y + 30.0;
                assert!(far_x || far_y);
            }
            if e.kind == EnemyKind::Lag {
                assert!(height_m_at(e.pos.y) >= 800.0);
            }
        }
    }

    #[test]
    fn enemies_enter_from_the_top_not_mid_screen() {
        // Simulate real play: the camera climbs in small steps and fill is called
        // every frame. Every enemy must spawn above the current screen top.
        let mut total = 0;
        for seed in 0..16u64 {
            let mut platforms = Generator::initial_platforms();
            let (mut pickups, mut enemies) = (Vec::new(), Vec::new());
            let mut g = Generator::new(seed, 1);
            let mut cam_top = 0.0f32;
            while cam_top > FLOOR_Y - 10_000.0 {
                let before = enemies.len();
                {
                    let mut out = Spawns {
                        platforms: &mut platforms,
                        pickups: &mut pickups,
                        enemies: &mut enemies,
                    };
                    g.fill(cam_top, false, &mut out);
                }
                for e in &enemies[before..] {
                    assert!(
                        e.pos.y <= cam_top - 40.0,
                        "seed {seed}: enemy at {:?} spawned on screen at cam_top {cam_top}",
                        e.pos
                    );
                }
                cam_top -= 8.0;
            }
            total += enemies.len();
        }
        assert!(total > 20, "expected enemies over 16 seeds, got {total}");
    }

    #[test]
    fn lag_spikes_keep_clear_of_the_reachable_chain() {
        let mut lags = 0;
        for seed in 0..64u64 {
            let (platforms, enemies) = generate_to(seed, 12_000.0);
            let chain: Vec<&Platform> = platforms.iter().filter(|p| p.guaranteed).collect();
            for e in enemies.iter().filter(|e| e.kind == EnemyKind::Lag) {
                lags += 1;
                for p in &chain {
                    let c = p.center();
                    if (e.pos.y - c.y).abs() <= LAG_CLEAR_Y {
                        assert!(
                            (e.pos.x - c.x).abs() >= LAG_CLEAR_X,
                            "seed {seed}: lag at {e:?} is {} px from pad {p:?}",
                            (e.pos.x - c.x).abs()
                        );
                    }
                }
            }
        }
        assert!(lags > 0, "no Lag Spikes generated over 64 seeds");
    }

    fn generate_event_to(
        seed: u64,
        top_m: f32,
        event: EventKind,
    ) -> (Vec<Platform>, Vec<Pickup>, Vec<Enemy>) {
        let mut platforms = Generator::initial_platforms();
        let (mut pickups, mut enemies) = (Vec::new(), Vec::new());
        let mut g = Generator::new(seed, 1);
        g.set_event(Some(event));
        let mut out = Spawns {
            platforms: &mut platforms,
            pickups: &mut pickups,
            enemies: &mut enemies,
        };
        g.fill(FLOOR_Y - top_m * 10.0, false, &mut out);
        (platforms, pickups, enemies)
    }

    #[test]
    fn glass_gauntlet_path_is_bouncing_glass_only() {
        for seed in 0..32u64 {
            let (platforms, _, _) = generate_event_to(seed, 600.0, EventKind::GlassGauntlet);
            let path: Vec<&Platform> = platforms
                .iter()
                .filter(|p| p.guaranteed && p.y < START_PAD_Y)
                .collect();
            assert!(path.len() > 10);
            for p in &path {
                assert_eq!(p.kind, PlatformKind::Breakable, "seed {seed}: {p:?}");
                assert!(p.bounce_then_break, "seed {seed}: gauntlet pad must bounce");
            }
            // Still a solvable chain: gaps and reach respected.
            let mut sorted: Vec<&Platform> = path.clone();
            sorted.sort_by(|a, b| b.y.total_cmp(&a.y));
            for w in sorted.windows(2) {
                let gap = w[0].y - w[1].y;
                assert!(gap <= MAX_GAP);
                assert!(wrap_dist(w[0].x, w[1].x) <= max_reach_dx(gap) + 0.01);
            }
        }
    }

    #[test]
    fn moving_gauntlet_path_is_moving_only() {
        for seed in 0..32u64 {
            let (platforms, _, _) = generate_event_to(seed, 600.0, EventKind::MovingGauntlet);
            let path: Vec<&Platform> = platforms
                .iter()
                .filter(|p| p.guaranteed && p.y < START_PAD_Y)
                .collect();
            assert!(path.len() > 10);
            for p in &path {
                assert_eq!(p.kind, PlatformKind::Moving, "seed {seed}: {p:?}");
                assert!(p.speed > 0.0);
            }
        }
    }

    #[test]
    fn loop_gauntlet_every_jump_requires_the_wrap() {
        for seed in 0..32u64 {
            let (platforms, _, _) = generate_event_to(seed, 600.0, EventKind::LoopGauntlet);
            let mut path: Vec<&Platform> = platforms
                .iter()
                .filter(|p| p.guaranteed && p.y < START_PAD_Y)
                .collect();
            path.sort_by(|a, b| b.y.total_cmp(&a.y));
            assert!(path.len() > 10);
            for w in path.windows(2) {
                assert_eq!(w[1].kind, PlatformKind::Normal, "seed {seed}");
                let gap = w[0].y - w[1].y;
                assert!(gap >= LOOP_MIN_GAP - 0.01, "seed {seed}: gap {gap}");
                let d = (w[0].x - w[1].x).abs();
                assert!(
                    d > WRAP_SPAN / 2.0,
                    "seed {seed}: direct jump possible, |dx| {d}"
                );
                assert!(
                    wrap_dist(w[0].x, w[1].x) <= max_reach_dx(gap) + 0.01,
                    "seed {seed}: wrap jump unreachable"
                );
            }
        }
    }

    #[test]
    fn enemy_swarm_multiplies_band_spawns() {
        let (_, normal) = generate_to(7, 6000.0);
        let (_, _, swarm) = generate_event_to(7, 6000.0, EventKind::EnemySwarm);
        assert!(
            swarm.len() >= normal.len() * 2,
            "swarm {} vs normal {}",
            swarm.len(),
            normal.len()
        );
        assert!(swarm.len() >= 10, "swarm should be dense: {}", swarm.len());
    }

    #[test]
    fn no_enemies_spawn_while_boost_active() {
        // Same seed, same height: with boost on, not a single enemy may spawn.
        for seed in [1, 7, 42, 1337, 0xDEAD_BEEF] {
            let mut platforms = Generator::initial_platforms();
            let (mut pickups, mut enemies) = (Vec::new(), Vec::new());
            let mut g = Generator::new(seed, 1);
            let mut out = Spawns {
                platforms: &mut platforms,
                pickups: &mut pickups,
                enemies: &mut enemies,
            };
            g.fill(FLOOR_Y - 6000.0, true, &mut out);
            assert!(
                enemies.is_empty(),
                "seed {seed}: {} enemies spawned during boost",
                enemies.len()
            );
            // Sanity: without the boost the same seed does produce enemies.
            let (_, _, normal) = generate_full_to(seed, 6000.0);
            assert!(
                !normal.is_empty(),
                "seed {seed}: expected enemies without boost"
            );
        }
    }

    #[test]
    fn power_shower_fills_the_sky_with_pickups() {
        let (_, normal_pickups, _) = generate_full_to(7, 2000.0);
        let (_, shower, _) = generate_event_to(7, 2000.0, EventKind::PowerShower);
        assert!(
            shower.len() >= normal_pickups.len() * 2 && shower.len() >= 15,
            "shower {} vs normal {}",
            shower.len(),
            normal_pickups.len()
        );
    }

    #[test]
    fn band_table_rows_sum_to_one() {
        for b in &BANDS {
            let sum = b.normal + b.moving + b.ghost + b.zipline;
            assert!((sum - 1.0).abs() < 1e-4);
            assert!(b.gap.1 <= MAX_GAP);
        }
        assert_eq!(band_for(0.0).min_m, 0.0);
        assert_eq!(band_for(1000.0).min_m, 800.0);
        assert_eq!(band_for(9999.0).min_m, 3500.0);
    }
}
