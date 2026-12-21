//! Platforms and the guaranteed-solvable generator (DESIGN §2.3, §2.6). Pure logic.

use std::collections::VecDeque;

use macroquad::math::Vec2;

use super::entities::{Enemy, EnemyKind, PowerUp, PowerUpKind};
use super::events::EventKind;
use super::player::{DT, GRAVITY};
use super::stages::Stage;
use crate::rng::Rng;

pub const FLOOR_Y: f32 = 740.0;
pub const START_PAD_Y: f32 = 660.0;
pub const PAD_W: f32 = 72.0;
pub const PAD_H: f32 = 14.0;
pub const BUMPER_H: f32 = 16.0;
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
/// A bunny spring may be followed by more bunnies, each this far above the last (px, 10 px = 1 m).
/// The spring apex is ~450 px, so the upper end still leaves room to land.
pub const CHAIN_GAP: (f32, f32) = (200.0, 400.0);
/// Share of glass decoys that carry a bunny: hit the bunny and the glass breaks too.
const GLASS_BUNNY_CHANCE: f32 = 0.35;
/// Minimum vertical distance between any two bunnies (px, 20 m).
const BUNNY_MIN_SPACING: f32 = 200.0;
/// Free air above a bunny's pad (px): no other pad may sit closer than this.
const BUNNY_HEADROOM: f32 = 60.0;
const BUNNY_PAD_CLEARANCE: f32 = 24.0;
const CHAIN_LONG_CHANCE: f32 = 0.03;
const CHAIN_ENEMY_CLEARANCE: f32 = 90.0;
const CHAIN_MAX_DX: f32 = 150.0;
pub const VANISH_TIME: f32 = 0.20;
pub const SHATTER_TIME: f32 = 0.6;
/// Pads are generated this far above the camera top. Must exceed `ENEMY_BAND + 80`
/// by a margin: an enemy band rolls ~`ENEMY_BAND + 80` px below the pad frontier,
/// so with a smaller GEN_AHEAD the band would land inside the visible screen and
/// enemies would pop in mid-screen instead of scrolling in from the top like pads.
pub const GEN_AHEAD: f32 = 620.0;
/// How far an up/down mover travels above its base.
pub const VERTICAL_TRAVEL: f32 = 400.0;
/// An up/down mover's column keeps this far (px, beyond a pad width) from other pads'
/// centers, so a player standing on a pad's edge is clear of it too.
const SWEEP_SIDE_CLEARANCE: f32 = 30.0;
/// And its lowest point stays this far above any pad in its column: a normal bounce
/// (152 px apex) plus the player's height.
const SWEEP_BOUNCE_CLEARANCE: f32 = 200.0;
/// Pad centers the generator remembers for clearance checks.
const RECENT_CAP: usize = 64;
/// Spacing of the points an up/down mover's sweep leaves in the generator's memory.
const VERTICAL_SWEEP_STEP: f32 = 60.0;
/// Spike row on a pad top: width and point height (px).
pub const SPIKE_W: f32 = 32.0;
pub const SPIKE_H: f32 = 15.0;
/// Stage 2+: chance a path pad without a bunny carries spikes, and a glass decoy does.
const SPIKE_CHANCE: f32 = 0.05;
const GLASS_SPIKE_CHANCE: f32 = 0.15;
/// Stage 2+: share of moving pads that travel up and down instead of sideways.
const VERTICAL_MOVER_CHANCE: f32 = 0.35;
/// World's End: chance any pad is a ghost pad that fades out once on screen.
const GHOST_CHANCE: f32 = 0.22;
/// Seconds a ghost pad takes to fade out after entering the screen, and after a bounce.
pub const GHOST_FADE_S: f32 = 3.0;
pub const GHOST_REFADE_S: f32 = 0.5;
/// After a restart, no enemy band starts closer than this above the safe pad.
pub const SAFE_ENEMY_CLEARANCE: f32 = 600.0;
pub const ENEMY_MIN_M: f32 = 350.0;
pub const ENEMY_BAND: f32 = 420.0;
/// Horizontal span of one full wrap (player wraps -16 <-> 496).
pub const WRAP_SPAN: f32 = 512.0;
/// Wrap Loop event: path gaps are forced at least this large so the horizontal reach
/// stays under half a wrap and every jump genuinely requires the screen wrap.
pub const LOOP_MIN_GAP: f32 = 124.0;
/// Enemy Swarm event: enemies per 420 px band instead of the usual single roll.
pub const SWARM_PER_BAND: i32 = 4;
/// Highest hit budget a break-after-use pad can roll on spawn.
pub const BREAK_PAD_MAX_HITS: u8 = 2;

/// Spawn roll for a break-after-use pad's hit budget: a 50/50 between a one-hit and a
/// two-hit break. The Break Platforms Gauntlet path uses this same roll.
fn roll_break_hits(rng: &mut Rng) -> u8 {
    if rng.chance(0.5) {
        BREAK_PAD_MAX_HITS
    } else {
        1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformKind {
    Regular,
    Moving,
    BreakImmediately,
    BreakAfterUse,
    Bumper,
}

/// A row of spikes on a pad top (Stage 2+): landing on it kills.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spike {
    /// x offset from the pad center.
    pub offset: f32,
    /// Already counted in the spikes-dodged stat.
    pub dodged: bool,
}

/// World's End ghost pad: still solid, but fades out once on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ghost {
    /// Seconds since it entered the screen or was last bounced on (`None` before).
    pub t: Option<f32>,
    /// Fade duration from the last reset: `GHOST_FADE_S`, then `GHOST_REFADE_S`.
    pub fade: f32,
}

impl Ghost {
    pub fn alpha(&self) -> f32 {
        match self.t {
            None => 1.0,
            Some(t) => (1.0 - t / self.fade).clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BunnySpring {
    /// x offset from the pad center.
    pub offset: f32,
    /// Seconds since last launch (>= SPRING_ANIM = at rest).
    pub anim: f32,
    /// Survives its bounce. Only the `play_demo` capture, which bounces on one spring
    /// for its whole window; in play a spring pops into hearts once used.
    pub endless: bool,
}

impl BunnySpring {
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
    /// Part of the guaranteed-reachable path (never a break-immediately pad).
    pub guaranteed: bool,
    pub spring: Option<BunnySpring>,
    pub spike: Option<Spike>,
    pub ghost: Option<Ghost>,
    pub bounces_left: u8,
    pub vanish: Option<f32>,
    pub shatter: Option<f32>,
    /// Landed on at least once this run (fresh-pad streak, docs/chat-triggers.md).
    pub used: bool,
    /// Stage 2 up/down mover (a `Moving` pad): travels between `base_y` (its lowest
    /// point, where the layout placed it) and `VERTICAL_TRAVEL` px above.
    pub vertical: bool,
    pub base_y: f32,
    /// `y` before this step's move, so a landing is checked against the swept surface.
    pub prev_y: f32,
}

impl Platform {
    pub fn new(kind: PlatformKind, x: f32, y: f32) -> Self {
        Platform {
            x,
            y,
            kind,
            speed: 0.0,
            dir: 1.0,
            guaranteed: kind != PlatformKind::BreakImmediately,
            spring: None,
            spike: None,
            ghost: None,
            bounces_left: 1,
            vanish: None,
            shatter: None,
            used: false,
            vertical: false,
            base_y: y,
            prev_y: y,
        }
    }

    pub fn height(&self) -> f32 {
        if self.kind == PlatformKind::Bumper {
            BUMPER_H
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
        self.vanish.is_some_and(|t| t >= VANISH_TIME)
            || self.shatter.is_some_and(|t| t >= SHATTER_TIME)
    }

    pub fn spring_x(&self) -> Option<f32> {
        self.spring.map(|s| self.x + s.offset)
    }

    pub fn spike_x(&self) -> Option<f32> {
        self.spike.map(|s| self.x + s.offset)
    }

    /// Highest point the pad reaches: the top of an up/down mover's sweep, else `y`.
    pub fn sweep_top(&self) -> f32 {
        if self.vertical {
            self.base_y - VERTICAL_TRAVEL
        } else {
            self.y
        }
    }

    /// Draw opacity: ghost pads fade, everything else is opaque.
    pub fn alpha(&self) -> f32 {
        self.ghost.map_or(1.0, |g| g.alpha())
    }

    pub fn update(&mut self) {
        self.prev_y = self.y;
        if self.kind == PlatformKind::Moving && self.vertical {
            // `dir` -1 rises, 1 sinks back to the base.
            self.y += self.dir * self.speed * DT;
            if self.y < self.base_y - VERTICAL_TRAVEL {
                self.y = self.base_y - VERTICAL_TRAVEL;
                self.dir = 1.0;
            } else if self.y > self.base_y {
                self.y = self.base_y;
                self.dir = -1.0;
            }
        } else if self.kind == PlatformKind::Moving {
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
        if let Some(Ghost { t: Some(t), .. }) = &mut self.ghost {
            *t += DT;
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
    pub regular: f32,
    pub moving: f32,
    pub break_after_use: f32,
    pub bumper: f32,
    pub speed: f32,
    pub break_immediately: f32,
    pub spring: f32,
    pub power: f32,
    pub enemy: f32,
}

#[rustfmt::skip]
pub const BANDS: [Band; 5] = [
    Band { min_m: 0.0,    gap: (46.0, 84.0),  regular: 0.90, moving: 0.10, break_after_use: 0.00, bumper: 0.00, speed: 75.0,  break_immediately: 0.00, spring: 0.14, power: 0.030, enemy: 0.00 },
    Band { min_m: 300.0,  gap: (58.0, 104.0), regular: 0.60, moving: 0.22, break_after_use: 0.12, bumper: 0.06, speed: 95.0,  break_immediately: 0.10, spring: 0.11, power: 0.040, enemy: 0.28 },
    Band { min_m: 800.0,  gap: (72.0, 120.0), regular: 0.38, moving: 0.32, break_after_use: 0.20, bumper: 0.10, speed: 120.0, break_immediately: 0.16, spring: 0.09, power: 0.040, enemy: 0.42 },
    Band { min_m: 1800.0, gap: (84.0, 130.0), regular: 0.24, moving: 0.38, break_after_use: 0.28, bumper: 0.10, speed: 140.0, break_immediately: 0.20, spring: 0.08, power: 0.035, enemy: 0.55 },
    Band { min_m: 3500.0, gap: (92.0, 136.0), regular: 0.18, moving: 0.44, break_after_use: 0.30, bumper: 0.08, speed: 155.0, break_immediately: 0.22, spring: 0.07, power: 0.035, enemy: 0.65 },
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
/// regular jump can still reach it: airtime until falling back to its top, at max speed,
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
    pub power_ups: &'a mut Vec<PowerUp>,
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
    /// Teaching pads still to place on the first screen (owner request): a
    /// Break-after-use pad, then a glass decoy, each beside the guaranteed path.
    intro: IntroPads,
    /// Active special event forcing the layout theme (DESIGN §2.7), set by the game,
    /// as `(kind, finish_y)`: `finish_y` is the world y of the event's checkered
    /// finish line, and pads above it generate normal again, so the theme stops at the
    /// line instead of running on for the generator's lookahead past it.
    event: Option<(EventKind, f32)>,
    /// World y of bunny chain pads still to place, highest last, and the x of the
    /// chain's latest pad.
    chain_pending: VecDeque<f32>,
    chain_x: f32,
    bunny_ys: VecDeque<f32>,
    /// Recent up/down movers as `(x, top y, base y)`: no extra pad goes in their way.
    sweeps: VecDeque<(f32, f32, f32)>,
    /// Recent glass decoys, which an up/down mover's sweep must miss too.
    decoys: VecDeque<Vec2>,
    /// Which stage's mechanics the new pads, pickups and enemies may use.
    stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IntroPads {
    BreakAfterUse,
    BreakImmediately,
    Done,
}

/// Highest world y (lowest on screen) where each teaching pad may go; both stay well
/// inside the first screen (camera top 0, HUD below y 58).
const INTRO_BREAK_AFTER_USE_MAX_Y: f32 = 590.0;
const INTRO_BREAK_IMMEDIATELY_MAX_Y: f32 = 470.0;
/// Horizontal distance from the path pad, so the teaching pad never overlaps it.
const INTRO_SIDE_DX: f32 = 190.0;

impl Generator {
    pub fn new(seed: u64) -> Self {
        let mut recent = VecDeque::new();
        recent.push_back(Vec2::new(240.0, START_PAD_Y + PAD_H / 2.0));
        Generator {
            rng: Rng::new(seed),
            prev_y: START_PAD_Y,
            prev_x: Some(240.0),
            next_band_bottom: FLOOR_Y - ENEMY_MIN_M * 10.0,
            recent,
            intro: IntroPads::BreakAfterUse,
            event: None,
            chain_pending: VecDeque::new(),
            chain_x: 240.0,
            bunny_ys: VecDeque::new(),
            sweeps: VecDeque::new(),
            decoys: VecDeque::new(),
            stage: Stage::One,
        }
    }

    /// Start generating afresh above a safe pad at `(x, y)` (stage transitions, debug
    /// runs at a height): no teaching pads, no pending chains, and no enemy band within
    /// `SAFE_ENEMY_CLEARANCE` above the pad.
    pub fn restart_at(&mut self, x: f32, y: f32, stage: Stage) {
        self.prev_y = y;
        self.prev_x = Some(x);
        self.recent.clear();
        self.recent.push_back(Vec2::new(x, y + PAD_H / 2.0));
        self.next_band_bottom = y - SAFE_ENEMY_CLEARANCE;
        self.intro = IntroPads::Done;
        self.event = None;
        self.chain_pending.clear();
        self.bunny_ys.clear();
        self.sweeps.clear();
        self.decoys.clear();
        self.stage = stage;
    }

    /// Force (or clear) the special-event layout theme. `finish_y` is the world y of
    /// the event's finish line; content above it is normal.
    pub fn set_event(&mut self, event: Option<(EventKind, f32)>) {
        self.event = event;
    }

    /// The event theme that applies at world height `y` (`None` at/above the finish
    /// line, or when no event runs).
    fn event_at(&self, y: f32) -> Option<EventKind> {
        match self.event {
            Some((kind, finish_y)) if y > finish_y => Some(kind),
            _ => None,
        }
    }

    /// Starting floor: 5 evenly spaced pads at y = 740 plus one at y = 660 over the spawn.
    pub fn initial_platforms() -> Vec<Platform> {
        let mut v: Vec<Platform> = (0..5)
            .map(|i| Platform::new(PlatformKind::Regular, 48.0 + 96.0 * i as f32, FLOOR_Y))
            .collect();
        v.push(Platform::new(PlatformKind::Regular, 240.0, START_PAD_Y));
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
        let mut acc = band.regular;
        if r < acc {
            return PlatformKind::Regular;
        }
        acc += band.moving;
        if r < acc {
            return PlatformKind::Moving;
        }
        acc += band.break_after_use;
        if r < acc {
            return PlatformKind::BreakAfterUse;
        }
        if band.bumper > 0.0 {
            PlatformKind::Bumper
        } else {
            PlatformKind::Regular
        }
    }

    fn pick_x(&mut self, gap: f32, y: f32, event: Option<EventKind>) -> f32 {
        let Some(px) = self.prev_x else {
            let x = self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X);
            return self.out_of_sweeps(x, y, None);
        };
        let reach = max_reach_dx(gap);
        if event == Some(EventKind::LoopGauntlet) {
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
                return self.out_of_sweeps(x, y, Some((px, reach)));
            }
        }
        let dx = self.rng.range_f32(-reach, reach).clamp(-160.0, 160.0);
        let x = (px + dx).clamp(STATIC_MIN_X, STATIC_MAX_X);
        self.out_of_sweeps(x, y, Some((px, reach)))
    }

    /// `x`, or the nearest spot beside it that keeps a pad at `y` out of every up/down
    /// mover's sweep while staying within `reach` of the last pad (`(x, reach)`); `x`
    /// itself when there is none. No-op without movers, so Stage 1 layouts never change.
    fn out_of_sweeps(&self, x: f32, y: f32, from: Option<(f32, f32)>) -> f32 {
        if self.clear_of_sweeps(x, y) {
            return x;
        }
        let ok = |c: f32| {
            (STATIC_MIN_X..=STATIC_MAX_X).contains(&c)
                && from.is_none_or(|(px, reach)| wrap_dist(c, px) <= reach)
                && self.clear_of_sweeps(c, y)
        };
        (1..=24)
            .flat_map(|k| [x + k as f32 * 12.0, x - k as f32 * 12.0])
            .find(|&c| ok(c))
            .unwrap_or(x)
    }

    fn step(&mut self, out: &mut Spawns) {
        let band = *band_for(height_m_at(self.prev_y));
        // The theme is evaluated at the current frontier; the new pad lands one gap
        // higher, which can only cross the finish line by a few meters at most.
        let event = self.event_at(self.prev_y);
        // Wrap Loop forces a big gap so the horizontal reach stays under half a wrap,
        // making the screen wrap genuinely required (LOOP_MIN_GAP derivation in DESIGN §2.7).
        let gap = if event == Some(EventKind::LoopGauntlet) {
            self.rng
                .range_f32(LOOP_MIN_GAP, band.gap.1.max(LOOP_MIN_GAP + 4.0))
                .min(MAX_GAP)
        } else {
            self.rng.range_f32(band.gap.0, band.gap.1).min(MAX_GAP)
        };
        let gap = self.clear_of_bunnies(gap);
        let y = self.prev_y - gap;
        let mut kind = self.pick_kind(&band);
        match event {
            Some(EventKind::BreakGauntlet) => kind = PlatformKind::BreakAfterUse,
            Some(EventKind::MovingGauntlet) => kind = PlatformKind::Moving,
            // Loop pads must be static so the forced wrap placement applies.
            Some(EventKind::LoopGauntlet) => kind = PlatformKind::Regular,
            Some(EventKind::BunnyParadise)
                if !matches!(kind, PlatformKind::Regular | PlatformKind::Moving) =>
            {
                kind = PlatformKind::Regular;
            }
            _ => {}
        }
        let vertical_x = (kind == PlatformKind::Moving
            && event.is_none()
            && self.stage.has_stage_2()
            && self.rng.chance(VERTICAL_MOVER_CHANCE))
        .then(|| self.vertical_x(gap, y))
        .flatten();
        let mut p = if let Some(x) = vertical_x {
            let mut p = Platform::new(kind, x, y);
            p.vertical = true;
            p.speed = band.speed * 0.8;
            // The layout spot is the middle of the sweep: half the travel each way.
            p.base_y = y + VERTICAL_TRAVEL / 2.0;
            p.y = p.sweep_top() + self.rng.range_f32(0.0, VERTICAL_TRAVEL);
            p.prev_y = p.y;
            p.dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            p
        } else if kind == PlatformKind::Moving {
            let x = self.rng.range_f32(MOVE_MIN_X, MOVE_MAX_X);
            let mut p = Platform::new(kind, x, y);
            p.speed = band.speed;
            p.dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
            p
        } else {
            let x = self.pick_x(gap, y, event);
            Platform::new(kind, x, y)
        };
        if kind == PlatformKind::BreakAfterUse {
            p.bounces_left = roll_break_hits(&mut self.rng);
        }
        if p.vertical {
            self.sweeps.push_back((p.x, p.sweep_top(), p.base_y));
            if self.sweeps.len() > 8 {
                self.sweeps.pop_front();
            }
        }
        let springy = matches!(kind, PlatformKind::Regular | PlatformKind::Moving) && !p.vertical;
        let bunny_everywhere = event == Some(EventKind::BunnyParadise);
        let mut chain_len = 0;
        if springy && (bunny_everywhere || (self.bunny_clear(y) && self.rng.chance(band.spring))) {
            self.note_bunny(y);
            // Events theme the path layout (gauntlets, paradise), so chains only run in normal
            // play, and not before the first-screen intro pads are out.
            if event.is_none()
                && matches!(self.intro, IntroPads::Done)
                && self.chain_pending.is_empty()
            {
                chain_len = self.roll_chain_len() - 1;
            }
            p.spring = Some(BunnySpring {
                offset: self.rng.range_f32(-22.0, 22.0),
                anim: SPRING_ANIM,
                endless: false,
            });
        }
        // Power Shower: a power-up on every plain pad plus one extra floating nearby.
        let power_chance = if event == Some(EventKind::PowerShower) {
            1.0
        } else {
            band.power
        };
        let mut powered = false;
        if kind == PlatformKind::Regular && p.spring.is_none() && self.rng.chance(power_chance) {
            powered = true;
            let pk = self.pick_power();
            out.power_ups.push(PowerUp {
                pos: Vec2::new(p.x, y - PICKUP_LIFT_CENTER),
                kind: pk,
                phase: self.rng.range_f32(0.0, std::f32::consts::TAU),
            });
            if event == Some(EventKind::PowerShower) {
                let pk = self.pick_power();
                out.power_ups.push(PowerUp {
                    pos: Vec2::new(
                        self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X),
                        y - PICKUP_LIFT_CENTER - self.rng.range_f32(30.0, 70.0),
                    ),
                    kind: pk,
                    phase: self.rng.range_f32(0.0, std::f32::consts::TAU),
                });
            }
        }
        let spikeable = matches!(
            kind,
            PlatformKind::Regular | PlatformKind::Moving | PlatformKind::BreakAfterUse
        );
        if self.stage.has_stage_2()
            && event.is_none()
            && spikeable
            && !powered
            && p.spring.is_none()
            && self.rng.chance(SPIKE_CHANCE)
        {
            p.spike = Some(self.roll_spike());
        }
        if self.stage.has_worlds_end() && event.is_none() && self.rng.chance(GHOST_CHANCE) {
            p.ghost = Some(Ghost {
                t: None,
                fade: GHOST_FADE_S,
            });
        }
        // While an event is active its themed layout reads clean: no glass decoys.
        let decoys_allowed = event.is_none();
        let dy = y + gap * self.rng.range_f32(0.35, 0.65);
        if decoys_allowed
            && band.break_immediately > 0.0
            && self.rng.chance(band.break_immediately)
            && !self.under_bunny(dy)
        {
            let mut dx = self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X);
            if !self.clear_of_sweeps(dx, dy) {
                let away = if dx < 240.0 { 200.0 } else { -200.0 };
                dx = (dx + away).clamp(STATIC_MIN_X, STATIC_MAX_X);
            }
            let mut glass = Platform::new(PlatformKind::BreakImmediately, dx, dy);
            if dy - y >= BUNNY_HEADROOM
                && self.bunny_clear(dy)
                && self.rng.chance(GLASS_BUNNY_CHANCE)
            {
                self.note_bunny(dy);
                glass.spring = Some(BunnySpring {
                    offset: self.rng.range_f32(-22.0, 22.0),
                    anim: SPRING_ANIM,
                    endless: false,
                });
            } else if self.stage.has_stage_2() && self.rng.chance(GLASS_SPIKE_CHANCE) {
                glass.spike = Some(self.roll_spike());
            }
            if self.clear_of_sweeps(glass.x, dy) {
                self.decoys.push_back(glass.center());
                if self.decoys.len() > 16 {
                    self.decoys.pop_front();
                }
                out.platforms.push(glass);
            }
        }
        self.intro_pad(&p, out);
        self.prev_x = (kind != PlatformKind::Moving || p.vertical).then_some(p.x);
        self.prev_y = y;
        if p.vertical {
            // The whole sweep is taken: enemies keep out of it.
            let mut sy = p.sweep_top();
            while sy < p.base_y {
                self.remember(Vec2::new(p.x, sy + PAD_H / 2.0));
                sy += VERTICAL_SWEEP_STEP;
            }
        }
        self.remember(Vec2::new(p.x, y + PAD_H / 2.0));
        if chain_len > 0 {
            let mut chain_y = y;
            for _ in 0..chain_len {
                chain_y -= self.rng.range_f32(CHAIN_GAP.0, CHAIN_GAP.1);
                self.chain_pending.push_back(chain_y);
            }
            self.chain_x = p.x;
        }
        out.platforms.push(p);
        self.emit_chain(out);
    }

    fn remember(&mut self, c: Vec2) {
        self.recent.push_back(c);
        if self.recent.len() > RECENT_CAP {
            self.recent.pop_front();
        }
    }

    /// An x for an up/down mover centered on `y`: in jump reach of the last static pad
    /// and clear of every recent pad its sweep (half the travel each way) passes, and of
    /// the bounce space over them, so it never scoops up a player bouncing in place.
    fn vertical_x(&mut self, gap: f32, y: f32) -> Option<f32> {
        let reach = max_reach_dx(gap);
        for _ in 0..16 {
            let x = self.rng.range_f32(STATIC_MIN_X, STATIC_MAX_X);
            if self.prev_x.is_some_and(|px| wrap_dist(x, px) > reach) {
                continue;
            }
            let clear = self.recent.iter().chain(&self.decoys).all(|r| {
                wrap_dist(r.x, x) >= PAD_W + SWEEP_SIDE_CLEARANCE
                    || r.y < y - VERTICAL_TRAVEL / 2.0 - PAD_H
                    || r.y > y + VERTICAL_TRAVEL / 2.0 + SWEEP_BOUNCE_CLEARANCE
            });
            if clear {
                return Some(x);
            }
        }
        None
    }

    /// Is a pad at `(x, y)` out of every recent up/down mover's way?
    fn clear_of_sweeps(&self, x: f32, y: f32) -> bool {
        self.sweeps.iter().all(|&(sx, top, base)| {
            wrap_dist(sx, x) >= PAD_W + 8.0 || y < top - PAD_H * 2.0 || y > base + PAD_H * 2.0
        })
    }

    fn roll_spike(&mut self) -> Spike {
        let room = PAD_W / 2.0 - SPIKE_W / 2.0 - 4.0;
        Spike {
            offset: self.rng.range_f32(-room, room),
            dodged: false,
        }
    }

    /// Pickup mix: Stage 2 adds the Energy Drink, World's End the Goddess Halo.
    fn pick_power(&mut self) -> PowerUpKind {
        let r = self.rng.next_f32();
        if self.stage.has_worlds_end() && r < 0.2 {
            return PowerUpKind::GoddessHalo;
        }
        if self.stage.has_stage_2() && r > 0.78 {
            return PowerUpKind::EnergyDrink;
        }
        let r = self.rng.next_f32();
        if r < 0.30 {
            PowerUpKind::LastSpurt
        } else if r < 0.65 {
            PowerUpKind::StudentHalo
        } else {
            PowerUpKind::Shield
        }
    }

    /// No bunny may sit within `BUNNY_MIN_SPACING` of another, chain pads still to come
    /// included.
    fn bunny_clear(&self, y: f32) -> bool {
        self.bunny_ys
            .iter()
            .chain(&self.chain_pending)
            .all(|b| (b - y).abs() >= BUNNY_MIN_SPACING)
    }

    /// Is `y` just above a bunny's pad, where the pod and its launch need free air?
    fn under_bunny(&self, y: f32) -> bool {
        self.bunny_ys
            .iter()
            .chain(&self.chain_pending)
            .any(|&b| y > b - BUNNY_HEADROOM && y <= b)
    }

    /// Adjust a path gap so the next pad never sits right above a bunny: clear of its
    /// headroom, or when that is out of jump range, just under the bunny's pad.
    fn clear_of_bunnies(&self, gap: f32) -> f32 {
        let mut gap = gap;
        for &b in self.bunny_ys.iter().chain(&self.chain_pending) {
            let y = self.prev_y - gap;
            if y > b - BUNNY_HEADROOM && y <= b {
                let over = self.prev_y - (b - BUNNY_HEADROOM);
                gap = if over <= MAX_GAP {
                    over
                } else {
                    self.prev_y - b - BUNNY_PAD_CLEARANCE
                };
            }
        }
        gap
    }

    fn note_bunny(&mut self, y: f32) {
        self.bunny_ys.push_back(y);
        if self.bunny_ys.len() > 16 {
            self.bunny_ys.pop_front();
        }
    }

    /// Bunnies in a chain: 1 to 4 most of the time, 5 to 10 only now and then.
    fn roll_chain_len(&mut self) -> i32 {
        if self.rng.chance(CHAIN_LONG_CHANCE) {
            self.rng.range_i32(5, 10)
        } else {
            let r = self.rng.next_f32();
            1 + [0.34, 0.62, 0.84].iter().filter(|&&t| r >= t).count() as i32
        }
    }

    /// Bunny chain pads are held back until the path frontier reaches their height, so
    /// the normal pads between them still generate and a chain pad can dodge them.
    fn emit_chain(&mut self, out: &mut Spawns) {
        while let Some(&y) = self.chain_pending.front() {
            if self.prev_y > y {
                break;
            }
            self.chain_pending.pop_front();
            let mut spot = None;
            for _ in 0..16 {
                let x = self
                    .rng
                    .range_f32(self.chain_x - CHAIN_MAX_DX, self.chain_x + CHAIN_MAX_DX)
                    .clamp(STATIC_MIN_X, STATIC_MAX_X);
                let c = Vec2::new(x, y + PAD_H / 2.0);
                let clear = self.clear_of_sweeps(x, y)
                    && self.recent.iter().all(|r| {
                        (c.x - r.x).abs() >= PAD_W + 8.0 || (c.y - r.y).abs() >= PAD_H + 6.0
                    })
                    && out
                        .enemies
                        .iter()
                        .all(|e| (e.pos - c).length() >= CHAIN_ENEMY_CLEARANCE);
                if clear {
                    spot = Some(x);
                    break;
                }
            }
            let Some(x) = spot else {
                // Nowhere to put it: the chain ends here.
                self.chain_pending.clear();
                break;
            };
            self.chain_x = x;
            self.note_bunny(y);
            let mut pad = Platform::new(PlatformKind::Regular, x, y);
            pad.guaranteed = false;
            pad.spring = Some(BunnySpring {
                offset: self.rng.range_f32(-22.0, 22.0),
                anim: SPRING_ANIM,
                endless: false,
            });
            self.recent.push_back(pad.center());
            if self.recent.len() > RECENT_CAP {
                self.recent.pop_front();
            }
            out.platforms.push(pad);
        }
    }

    /// Off-path extras (not `guaranteed`) at the height of path pad `p`, on the far side.
    fn intro_pad(&mut self, p: &Platform, out: &mut Spawns) {
        let (kind, max_y, next) = match self.intro {
            IntroPads::BreakAfterUse => (
                PlatformKind::BreakAfterUse,
                INTRO_BREAK_AFTER_USE_MAX_Y,
                IntroPads::BreakImmediately,
            ),
            IntroPads::BreakImmediately => (
                PlatformKind::BreakImmediately,
                INTRO_BREAK_IMMEDIATELY_MAX_Y,
                IntroPads::Done,
            ),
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
        if kind == PlatformKind::BreakAfterUse {
            pad.bounces_left = roll_break_hits(&mut self.rng);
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
        let count = if self.event_at(bottom - ENEMY_BAND / 2.0) == Some(EventKind::EnemySwarm) {
            SWARM_PER_BAND
        } else {
            1
        };
        for _ in 0..count {
            let kind = self.pick_enemy(m);
            let mut half = kind.size() / 2.0;
            if kind == EnemyKind::WingedSlime {
                half.y += super::entities::WING_SPAN_Y;
            }
            for _ in 0..10 {
                let pos = Vec2::new(
                    self.rng.range_f32(50.0, 430.0),
                    self.rng.range_f32(bottom - ENEMY_BAND, bottom),
                );
                if self.clear_of_path(pos, half) {
                    let phase = self.rng.range_f32(0.0, 3.0);
                    let dir = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                    out.enemies.push(Enemy::new(kind, pos, phase, dir));
                    break;
                }
            }
        }
    }

    fn pick_enemy(&mut self, m: f32) -> EnemyKind {
        if self.stage.has_worlds_end() && self.rng.chance(0.35) {
            return EnemyKind::WingedSlime;
        }
        if m < 800.0 {
            return EnemyKind::Slime;
        }
        if self.rng.next_f32() < 0.61 {
            EnemyKind::Cloud
        } else {
            EnemyKind::Slime
        }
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

    fn generate_full_to(seed: u64, top_m: f32) -> (Vec<Platform>, Vec<PowerUp>, Vec<Enemy>) {
        let mut platforms = Generator::initial_platforms();
        let (mut power_ups, mut enemies) = (Vec::new(), Vec::new());
        let mut g = Generator::new(seed);
        let mut out = Spawns {
            platforms: &mut platforms,
            power_ups: &mut power_ups,
            enemies: &mut enemies,
        };
        g.fill(FLOOR_Y - top_m * 10.0, false, &mut out);
        (platforms, power_ups, enemies)
    }

    fn generate_to(seed: u64, top_m: f32) -> (Vec<Platform>, Vec<Enemy>) {
        let (platforms, _, enemies) = generate_full_to(seed, top_m);
        (platforms, enemies)
    }

    /// Layout of `stage` generated from a safe pad at `from_m` up to `top_m`.
    fn generate_stage(
        seed: u64,
        stage: Stage,
        from_m: f32,
        top_m: f32,
    ) -> (Vec<Platform>, Vec<PowerUp>, Vec<Enemy>) {
        let y = FLOOR_Y - from_m * 10.0;
        let mut platforms = vec![Platform::new(PlatformKind::Regular, 240.0, y)];
        let (mut power_ups, mut enemies) = (Vec::new(), Vec::new());
        let mut g = Generator::new(seed);
        g.restart_at(240.0, y, stage);
        let mut out = Spawns {
            platforms: &mut platforms,
            power_ups: &mut power_ups,
            enemies: &mut enemies,
        };
        g.fill(FLOOR_Y - top_m * 10.0, false, &mut out);
        (platforms, power_ups, enemies)
    }

    /// Where a pad's path position is: the middle of an up/down mover's sweep.
    fn layout_y(p: &Platform) -> f32 {
        if p.vertical {
            p.base_y - VERTICAL_TRAVEL / 2.0
        } else {
            p.y
        }
    }

    #[test]
    fn stage_1_has_none_of_the_later_mechanics() {
        let (platforms, power_ups, enemies) = generate_full_to(5, 9000.0);
        assert!(
            platforms
                .iter()
                .all(|p| p.spike.is_none() && !p.vertical && p.ghost.is_none())
        );
        assert!(
            power_ups
                .iter()
                .all(|p| !matches!(p.kind, PowerUpKind::EnergyDrink | PowerUpKind::GoddessHalo))
        );
        assert!(enemies.iter().all(|e| e.kind != EnemyKind::WingedSlime));
    }

    #[test]
    fn stage_2_brings_spikes_up_down_pads_and_energy_drinks_only() {
        let (mut spikes, mut glass_spikes, mut lifts, mut drinks) = (0, 0, 0, 0);
        for seed in 0..20 {
            let (platforms, power_ups, enemies) = generate_stage(seed, Stage::Two, 2500.0, 5000.0);
            for p in &platforms {
                if p.spike.is_some() {
                    spikes += 1;
                    assert!(
                        p.spring.is_none(),
                        "seed {seed}: spike and bunny on one pad"
                    );
                    assert!(p.kind != PlatformKind::Bumper);
                    if p.kind == PlatformKind::BreakImmediately {
                        glass_spikes += 1;
                    }
                }
                if p.vertical {
                    lifts += 1;
                    assert!(p.kind == PlatformKind::Moving && p.spring.is_none());
                    assert!(p.y >= p.base_y - VERTICAL_TRAVEL && p.y <= p.base_y);
                }
                assert!(p.ghost.is_none());
            }
            drinks += power_ups
                .iter()
                .filter(|p| p.kind == PowerUpKind::EnergyDrink)
                .count();
            assert!(power_ups.iter().all(|p| p.kind != PowerUpKind::GoddessHalo));
            assert!(enemies.iter().all(|e| e.kind != EnemyKind::WingedSlime));
        }
        assert!(
            spikes > 25 && glass_spikes > 2,
            "{spikes} spikes, {glass_spikes} on glass"
        );
        assert!(lifts > 20, "{lifts} up/down pads");
        assert!(drinks > 3, "{drinks} energy drinks");
    }

    #[test]
    fn spikes_always_leave_room_to_land_beside_them() {
        let (platforms, _, _) = generate_stage(3, Stage::Two, 2500.0, 6000.0);
        for p in platforms.iter().filter(|p| p.spike.is_some()) {
            let off = p.spike.unwrap().offset.abs();
            assert!(
                off + SPIKE_W / 2.0 <= PAD_W / 2.0 - 4.0,
                "spike hangs off the pad"
            );
        }
    }

    #[test]
    fn up_down_pads_sweep_clear_of_every_other_pad() {
        for seed in 0..20 {
            let (platforms, _, _) = generate_stage(seed, Stage::Two, 2500.0, 6000.0);
            for v in platforms.iter().filter(|p| p.vertical) {
                let top = v.base_y - VERTICAL_TRAVEL;
                for o in &platforms {
                    if std::ptr::eq(o, v) {
                        continue;
                    }
                    let in_way = wrap_dist(o.x, v.x) < PAD_W
                        && layout_y(o) > top + PAD_H
                        && layout_y(o) < v.base_y - PAD_H;
                    // Sideways movers sweep the whole width and cross every column.
                    let sideways = o.kind == PlatformKind::Moving && !o.vertical;
                    assert!(
                        !in_way || o.vertical || sideways,
                        "seed {seed}: {:?} at ({}, {}) sits in the sweep at x {} {}..{}",
                        o.kind,
                        o.x,
                        o.y,
                        v.x,
                        top,
                        v.base_y
                    );
                }
            }
        }
    }

    #[test]
    fn stage_path_stays_within_jump_reach() {
        for stage in [Stage::Two, Stage::WorldsEnd] {
            for seed in 0..10 {
                let (platforms, _, _) = generate_stage(seed, stage, 2500.0, 9000.0);
                let mut path: Vec<&Platform> = platforms.iter().filter(|p| p.guaranteed).collect();
                path.sort_by(|a, b| layout_y(b).total_cmp(&layout_y(a)));
                for w in path.windows(2) {
                    let gap = layout_y(w[0]) - layout_y(w[1]);
                    assert!(gap <= MAX_GAP, "{stage:?} seed {seed}: gap {gap}");
                    let horizontal = |p: &Platform| p.kind == PlatformKind::Moving && !p.vertical;
                    if !horizontal(w[0]) && !horizontal(w[1]) && gap > 1.0 {
                        assert!(
                            wrap_dist(w[0].x, w[1].x) <= max_reach_dx(gap) + 0.01,
                            "{stage:?} seed {seed}: out of reach at y {}",
                            w[1].y
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn worlds_end_adds_ghost_pads_winged_slimes_and_the_goddess_halo() {
        let (mut ghosts, mut winged, mut halos, mut spikes) = (0, 0, 0, 0);
        for seed in 0..40 {
            let (platforms, power_ups, enemies) =
                generate_stage(seed, Stage::WorldsEnd, 5000.0, 9000.0);
            ghosts += platforms.iter().filter(|p| p.ghost.is_some()).count();
            spikes += platforms.iter().filter(|p| p.spike.is_some()).count();
            winged += enemies
                .iter()
                .filter(|e| e.kind == EnemyKind::WingedSlime)
                .count();
            halos += power_ups
                .iter()
                .filter(|p| p.kind == PowerUpKind::GoddessHalo)
                .count();
        }
        assert!(ghosts > 100, "{ghosts} ghost pads");
        assert!(winged > 10, "{winged} winged slimes");
        assert!(halos > 4, "{halos} goddess halos");
        assert!(spikes > 15, "stage 2 mechanics stay: {spikes} spikes");
    }

    #[test]
    fn restart_keeps_enemies_away_from_the_safe_pad() {
        for seed in 0..30 {
            let (_, _, enemies) = generate_stage(seed, Stage::WorldsEnd, 5000.0, 6000.0);
            let pad_y = FLOOR_Y - 5000.0 * 10.0;
            for e in &enemies {
                assert!(
                    e.pos.y < pad_y - SAFE_ENEMY_CLEARANCE + ENEMY_BAND,
                    "seed {seed}"
                );
                assert!(
                    e.pos.y < pad_y - 300.0,
                    "seed {seed}: enemy {} above the pad",
                    pad_y - e.pos.y
                );
            }
        }
    }

    #[test]
    fn ghost_pads_fade_then_flash_back_on_a_bounce() {
        let mut p = Platform::new(PlatformKind::Regular, 100.0, 100.0);
        p.ghost = Some(Ghost {
            t: None,
            fade: GHOST_FADE_S,
        });
        assert_eq!(p.alpha(), 1.0);
        p.update();
        assert_eq!(p.alpha(), 1.0, "no fade before entering the screen");
        p.ghost.as_mut().unwrap().t = Some(0.0);
        for _ in 0..(GHOST_FADE_S / DT) as usize / 2 {
            p.update();
        }
        assert!((p.alpha() - 0.5).abs() < 0.02, "{}", p.alpha());
        for _ in 0..(GHOST_FADE_S / DT) as usize {
            p.update();
        }
        assert_eq!(p.alpha(), 0.0);
        assert!(p.solid(), "an invisible ghost pad still works");
        let g = p.ghost.as_mut().unwrap();
        g.t = Some(0.0);
        g.fade = GHOST_REFADE_S;
        assert_eq!(p.alpha(), 1.0);
        for _ in 0..(GHOST_REFADE_S / DT) as usize + 1 {
            p.update();
        }
        assert_eq!(p.alpha(), 0.0);
    }

    #[test]
    fn up_down_pads_travel_400_px() {
        let mut p = Platform::new(PlatformKind::Moving, 100.0, 1000.0);
        p.vertical = true;
        p.speed = 100.0;
        p.dir = -1.0;
        let (mut lo, mut hi) = (p.y, p.y);
        for _ in 0..(12.0 / DT) as usize {
            p.update();
            lo = lo.min(p.y);
            hi = hi.max(p.y);
            assert_eq!(p.x, 100.0);
        }
        assert_eq!(hi, 1000.0);
        assert!((hi - lo - VERTICAL_TRAVEL).abs() < 0.01, "{}", hi - lo);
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
                if let (
                    PlatformKind::Regular | PlatformKind::BreakAfterUse | PlatformKind::Bumper,
                    true,
                ) = (w[1].kind, w[0].kind != PlatformKind::Moving && gap > 1.0)
                {
                    assert!(wrap_dist(w[0].x, w[1].x) <= max_reach_dx(gap) + 0.01);
                }
            }
            assert!(
                platforms
                    .iter()
                    .all(|p| !(p.guaranteed && p.kind == PlatformKind::BreakImmediately))
            );
        }
    }

    #[test]
    fn first_screen_always_teaches_a_ghost_pad_and_a_glass_decoy() {
        for seed in 0..200 {
            let (platforms, _) = generate_to(seed, 80.0);
            for kind in [PlatformKind::BreakAfterUse, PlatformKind::BreakImmediately] {
                let pad = platforms
                    .iter()
                    .find(|p| p.kind == kind && p.y > 100.0 && p.y <= INTRO_BREAK_AFTER_USE_MAX_Y)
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
        }
    }

    #[test]
    fn enemies_enter_from_the_top_not_mid_screen() {
        // Simulate real play: the camera climbs in small steps and fill is called
        // every frame. Every enemy must spawn above the current screen top.
        let mut total = 0;
        for seed in 0..16u64 {
            let mut platforms = Generator::initial_platforms();
            let (mut power_ups, mut enemies) = (Vec::new(), Vec::new());
            let mut g = Generator::new(seed);
            let mut cam_top = 0.0f32;
            while cam_top > FLOOR_Y - 10_000.0 {
                let before = enemies.len();
                {
                    let mut out = Spawns {
                        platforms: &mut platforms,
                        power_ups: &mut power_ups,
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

    fn generate_event_to(
        seed: u64,
        top_m: f32,
        event: EventKind,
    ) -> (Vec<Platform>, Vec<PowerUp>, Vec<Enemy>) {
        let mut platforms = Generator::initial_platforms();
        let (mut power_ups, mut enemies) = (Vec::new(), Vec::new());
        let mut g = Generator::new(seed);
        // Unbounded finish line: the whole generated column is event-themed.
        g.set_event(Some((event, f32::NEG_INFINITY)));
        let mut out = Spawns {
            platforms: &mut platforms,
            power_ups: &mut power_ups,
            enemies: &mut enemies,
        };
        g.fill(FLOOR_Y - top_m * 10.0, false, &mut out);
        (platforms, power_ups, enemies)
    }

    #[test]
    fn break_pads_roll_one_or_two_hits_on_spawn() {
        // Normal play (no event): every BreakAfterUse pad spawns with a 50/50 1-or-2
        // hit budget, and both values show up at roughly that rate.
        let mut ones = 0;
        let mut twos = 0;
        for seed in 0..8u64 {
            let (platforms, _) = generate_to(seed, 6000.0);
            for p in platforms
                .iter()
                .filter(|p| p.kind == PlatformKind::BreakAfterUse)
            {
                match p.bounces_left {
                    1 => ones += 1,
                    2 => twos += 1,
                    n => panic!("seed {seed}: break pad rolled {n} hits"),
                }
            }
        }
        let total = ones + twos;
        assert!(total > 40, "expected plenty of break pads, got {total}");
        let two_share = twos as f32 / total as f32;
        assert!(
            (0.35..=0.65).contains(&two_share),
            "two-hit share {two_share:.2} of {total} pads should be near 50/50"
        );
    }

    #[test]
    fn no_two_bunnies_are_within_20_m() {
        for seed in 0..8u64 {
            let (platforms, _) = generate_to(seed, 5_000.0);
            let mut ys: Vec<f32> = platforms
                .iter()
                .filter(|p| p.spring.is_some())
                .map(|p| p.y)
                .collect();
            ys.sort_by(f32::total_cmp);
            assert!(ys.len() > 10);
            for w in ys.windows(2) {
                assert!(
                    w[1] - w[0] >= BUNNY_MIN_SPACING - 0.01,
                    "seed {seed}: {w:?}"
                );
            }
        }
    }

    #[test]
    fn no_pad_sits_right_above_a_bunny() {
        for seed in 0..8u64 {
            let (platforms, _) = generate_to(seed, 5_000.0);
            for b in platforms.iter().filter(|p| p.spring.is_some()) {
                for o in &platforms {
                    assert!(
                        !(o.y > b.y - BUNNY_HEADROOM + 0.01 && o.y < b.y - 0.01),
                        "seed {seed}: {:?} pad at {} right above the bunny {:?} at {}",
                        o.kind,
                        o.y,
                        b.kind,
                        b.y
                    );
                }
            }
        }
    }

    #[test]
    fn bunny_chain_lengths_are_mostly_short() {
        let mut g = Generator::new(5);
        let rolls: Vec<i32> = (0..20_000).map(|_| g.roll_chain_len()).collect();
        assert!(rolls.iter().all(|n| (1..=10).contains(n)));
        let long = rolls.iter().filter(|&&n| n >= 5).count() as f32 / rolls.len() as f32;
        assert!(long > 0.0 && long < 0.06, "long share {long}");
        for n in 1..=4 {
            assert!(rolls.contains(&n));
        }
    }

    #[test]
    fn bunny_chain_pads_are_extras_that_never_overlap_the_path() {
        let mut chain_pads = 0;
        for seed in 0..8u64 {
            let (platforms, _) = generate_to(seed, 5_000.0);
            for c in platforms
                .iter()
                .filter(|p| !p.guaranteed && p.kind == PlatformKind::Regular && p.spring.is_some())
            {
                chain_pads += 1;
                let others = platforms
                    .iter()
                    .filter(|o| !std::ptr::eq(*o, c) && o.kind != PlatformKind::BreakImmediately);
                for o in others {
                    let clear = (o.y - c.y).abs() >= PAD_H
                        || o.kind == PlatformKind::Moving
                        || (o.x - c.x).abs() >= PAD_W;
                    assert!(clear, "seed {seed}: chain pad at {} overlaps {o:?}", c.y);
                }
            }
        }
        assert!(chain_pads > 20, "got {chain_pads}");
    }

    #[test]
    fn bunny_paradise_puts_a_bunny_on_every_path_pad() {
        for seed in 0..16u64 {
            let (platforms, _, _) = generate_event_to(seed, 600.0, EventKind::BunnyParadise);
            let path: Vec<&Platform> = platforms
                .iter()
                .filter(|p| p.guaranteed && p.y < START_PAD_Y)
                .collect();
            assert!(path.len() > 10);
            assert!(path.iter().all(|p| p.spring.is_some()), "seed {seed}");
        }
    }

    #[test]
    fn break_gauntlet_path_is_break_pads_with_the_same_spawn_roll() {
        let mut ones = 0;
        let mut twos = 0;
        for seed in 0..32u64 {
            let (platforms, _, _) = generate_event_to(seed, 600.0, EventKind::BreakGauntlet);
            let path: Vec<&Platform> = platforms
                .iter()
                .filter(|p| p.guaranteed && p.y < START_PAD_Y)
                .collect();
            assert!(path.len() > 10);
            for p in &path {
                assert_eq!(p.kind, PlatformKind::BreakAfterUse, "seed {seed}: {p:?}");
                match p.bounces_left {
                    1 => ones += 1,
                    2 => twos += 1,
                    n => panic!("seed {seed}: gauntlet pad rolled {n} hits"),
                }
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
        assert!(
            ones > 0 && twos > 0,
            "the gauntlet uses the same 1-or-2 roll"
        );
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
                assert_eq!(w[1].kind, PlatformKind::Regular, "seed {seed}");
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
        let (_, regular) = generate_to(7, 6000.0);
        let (_, _, swarm) = generate_event_to(7, 6000.0, EventKind::EnemySwarm);
        assert!(
            swarm.len() >= regular.len() * 2,
            "swarm {} vs regular {}",
            swarm.len(),
            regular.len()
        );
        assert!(swarm.len() >= 10, "swarm should be dense: {}", swarm.len());
    }

    #[test]
    fn event_theme_stops_at_the_finish_line() {
        let finish_y = FLOOR_Y - 600.0 * 10.0;
        let mut g = Generator::new(7);
        g.set_event(Some((EventKind::MovingGauntlet, finish_y)));
        // Unit level: the theme applies below the line, not at/above it.
        assert_eq!(g.event_at(finish_y + 1.0), Some(EventKind::MovingGauntlet));
        assert_eq!(g.event_at(finish_y), None);
        assert_eq!(g.event_at(finish_y - 100.0), None);
        g.set_event(None);
        assert_eq!(g.event_at(finish_y + 1.0), None);

        // Generated level: every path pad inside the zone is moving, and above the
        // finish line the pads are back to the normal mix (not all moving).
        let mut g = Generator::new(7);
        g.set_event(Some((EventKind::MovingGauntlet, finish_y)));
        let mut platforms = Generator::initial_platforms();
        let (mut power_ups, mut enemies) = (Vec::new(), Vec::new());
        let mut out = Spawns {
            platforms: &mut platforms,
            power_ups: &mut power_ups,
            enemies: &mut enemies,
        };
        g.fill(FLOOR_Y - 900.0 * 10.0, false, &mut out);
        // Generated pads only: the starting floor below START_PAD_Y is never themed.
        let inside: Vec<&Platform> = platforms
            .iter()
            .filter(|p| p.guaranteed && p.y > finish_y && p.y < START_PAD_Y)
            .collect();
        let above: Vec<&Platform> = platforms
            .iter()
            .filter(|p| p.guaranteed && p.y < finish_y)
            .collect();
        assert!(!inside.is_empty() && !above.is_empty());
        assert!(
            inside.iter().all(|p| p.kind == PlatformKind::Moving),
            "all path pads inside the zone are moving"
        );
        assert!(
            above.iter().any(|p| p.kind != PlatformKind::Moving),
            "pads above the finish line are the normal mix again"
        );
    }

    #[test]
    fn no_enemies_spawn_while_boost_active() {
        // Same seed, same height: with boost on, not a single enemy may spawn.
        for seed in [1, 7, 42, 1337, 0xDEAD_BEEF] {
            let mut platforms = Generator::initial_platforms();
            let (mut power_ups, mut enemies) = (Vec::new(), Vec::new());
            let mut g = Generator::new(seed);
            let mut out = Spawns {
                platforms: &mut platforms,
                power_ups: &mut power_ups,
                enemies: &mut enemies,
            };
            g.fill(FLOOR_Y - 6000.0, true, &mut out);
            assert!(
                enemies.is_empty(),
                "seed {seed}: {} enemies spawned during boost",
                enemies.len()
            );
            // Sanity: without the boost the same seed does produce enemies.
            let (_, _, regular) = generate_full_to(seed, 6000.0);
            assert!(
                !regular.is_empty(),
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
            "shower {} vs regular {}",
            shower.len(),
            normal_pickups.len()
        );
    }

    #[test]
    fn band_table_rows_sum_to_one() {
        for b in &BANDS {
            let sum = b.regular + b.moving + b.break_after_use + b.bumper;
            assert!((sum - 1.0).abs() < 1e-4);
            assert!(b.gap.1 <= MAX_GAP);
        }
        assert_eq!(band_for(0.0).min_m, 0.0);
        assert_eq!(band_for(1000.0).min_m, 800.0);
        assert_eq!(band_for(9999.0).min_m, 3500.0);
    }
}
