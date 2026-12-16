//! One run of the jumper: physics, generator, power-ups, enemies, particles and
//! the in-game HUD (DESIGN §2, §5.2, §6.3, §13). `update` is one fixed 1/60 s step and is
//! free of drawing; `draw` renders the playfield + HUD into the current logical camera.

pub mod danmaku;
pub mod entities;
pub mod events;
pub mod hud;
pub mod particles;
pub mod platforms;
pub mod player;
pub mod sprites;

use macroquad::math::{Rect, Vec2};

use crate::audio::sfx::Sfx;
use crate::content::{self, Perk};
use crate::economy::RunStats;
use crate::render::Fonts;
use crate::render::palette::{self as pal, rgb};
use crate::rng::Rng;
use danmaku::{ChatEvent, ChatMemory, Danmaku};
use entities::{Enemy, EnemyKind, Pickup, PickupKind, SHIELD_INVULN};
use events::{
    ActiveEvent, EVENT_COOLDOWN_M, EVENT_MIN_M, EVENT_ROLL_CHANCE, EVENT_SURGE_LINES, EventKind,
    MONEY_RUSH_PER_TICK, MONEY_RUSH_TICK_S, SCREEN_M,
};
use particles::{Particles, Shape, TRAIL_INTERVAL};
use platforms::{FLOOR_Y, Generator, Platform, PlatformKind, SPRING_H, SPRING_HALF_W, Spawns};
use player::{
    DT, FLIP_TIME, Flight, GRAVITY, HITBOX_H, HITBOX_W, Player, Power, TERMINAL_VY, Tuning,
};

/// Hazel-Hex's soft bounce off Copium Glass before it shatters.
const GLASS_CHARM_VY: f32 = -560.0;
const REGEN_SECS: f32 = 20.0;

/// Camera keeps the player top this far below the screen top (upward-only tracking).
pub const CAMERA_LEAD: f32 = 340.0;
/// Run ends when the player top drops below `camera_top + FALL_LINE`.
pub const FALL_LINE: f32 = 830.0;
pub const LANDING_SLACK: f32 = 4.0;
pub const CULL_BELOW: f32 = 900.0;
pub const TOUCH_HINT_TIME: f32 = 3.0;
/// A pad caught this low on screen counts as a near-death save for chat.
const NEAR_DEATH_SCREEN_Y: f32 = 700.0;
/// Fresh-pad combo starts showing mid-screen at this streak length (docs/chat-triggers.md).
pub const COMBO_MIN_SHOW: u32 = 5;
/// Fresh-pad combo cap: 100 is the max.
pub const COMBO_MAX: u32 = 100;
/// Combo milestone that triggers the SIX SEVEEEEN comments surge (docs/chat-triggers.md).
pub const COMBO_SIX_SEVEN: u32 = 67;

/// Used-pad re-landings that crack the combo instead of resetting it, by combo tier
/// (docs/chat-triggers.md "Fresh-pad streak rules"): muted (<= 20) resets immediately,
/// pink (21..50) gets 1 crack, yellow (51..99) gets 3, rainbow (100) gets 5. One more
/// consecutive reuse past the allowance resets the combo to 0.
fn combo_crack_allowance(streak: u32) -> u32 {
    if streak >= COMBO_MAX {
        5
    } else if streak > 50 {
        3
    } else if streak > 20 {
        1
    } else {
        0
    }
}
/// Doomed screen darkening (docs/chat-triggers.md): peak overlay alpha, faded in over
/// `DOOMED_FADE_S` so the veil eases in instead of popping.
pub const DOOMED_ALPHA: f32 = 0.28;
pub const DOOMED_FADE_S: f32 = 0.3;
/// Small horizontal slack for a doomed-check rescue, in px. `max_speed * fall_time` is
/// already an upper bound on horizontal travel, so this only forgives edge cases.
const RESCUE_SLACK: f32 = 8.0;
/// Vertical margin on the soft-lock jump reach, in px: a pad that needs the exact apex
/// does not count as reachable.
const SOFT_LOCK_MARGIN: f32 = 4.0;
/// Horizontal slack on a soft-lock hop, in px: the reach is already an upper bound, so
/// this only forgives edge cases (the fall check's `RESCUE_SLACK`).
const SOFT_LOCK_X_SLACK: f32 = 8.0;
/// Soft-lock frontier band: the run is still savable when a reachable surface is within
/// one screen (800 px) of the highest generated pad — the generator keeps the guaranteed
/// path ahead of the camera, so getting back up there lets the climb continue.
const SOFT_LOCK_PROGRESS_PX: f32 = 800.0;
/// The world holds a few dozen pads plus enemies; this cap keeps the BFS on the stack
/// with no per-step allocation (Android). Anything beyond it is simply not a node.
const MAX_LANDABLES: usize = 128;
/// Doomed checks step the BFS once every this many fixed steps: surfaces barely move
/// between checks, and the per-step fall test still runs every frame.
const SOFT_LOCK_CHECK_STEPS: u32 = 6;
/// Seconds a soft-lock must hold before the camera starts rising, so the dim and the
/// `Doomed` chat land first.
const SOFT_LOCK_GRACE_S: f32 = 1.0;
/// Px/s the camera rises (cam_top drops) while a run is soft-locked. A player bouncing a
/// screen below the top has 170-320 px to be caught, so the run ends ~4-6 s after onset.
const SOFT_LOCK_RISE_SPEED: f32 = 40.0;

/// One node of the soft-lock bounce graph: a landable top, its horizontal span (a moving
/// surface covers its whole travel range) and the launch speed a bounce off it gets.
#[derive(Clone, Copy)]
struct Landable {
    top: f32,
    x_lo: f32,
    x_hi: f32,
    launch_vy: f32,
}

impl Landable {
    const EMPTY: Landable = Landable {
        top: 0.0,
        x_lo: 0.0,
        x_hi: 0.0,
        launch_vy: 0.0,
    };
}

/// Seconds until a flight launched at `vy` (negative = up, y grows down) is back at
/// `rise` px above its start (`rise` negative for a drop). The return crossing is used,
/// matching the generator's `max_reach_dx` model, so a jump that only just clears a gap
/// still counts. `None` when the apex is short of that height.
fn airtime(rise: f32, vy: f32) -> Option<f32> {
    let up = (-vy).max(0.0);
    let disc = up * up - 2.0 * GRAVITY * rise;
    if disc < 0.0 {
        return None;
    }
    Some((up + disc.sqrt()) / GRAVITY)
}

/// Horizontal gap between spans `a` and `b` on a wrapped 512 px ring.
fn span_gap(a_lo: f32, a_hi: f32, b_lo: f32, b_hi: f32) -> f32 {
    (b_lo - a_hi).max(a_lo - b_hi).max(0.0)
}

/// Seconds to fall `d` px starting at downward speed `vy` under GRAVITY, capped at
/// TERMINAL_VY (exact constant-acceleration integration).
fn fall_time(d: f32, vy: f32) -> f32 {
    if d <= 0.0 {
        return 0.0;
    }
    let t_term = ((TERMINAL_VY - vy) / GRAVITY).max(0.0);
    let d_term = vy * t_term + 0.5 * GRAVITY * t_term * t_term;
    if d <= d_term {
        ((vy * vy + 2.0 * GRAVITY * d).sqrt() - vy) / GRAVITY
    } else {
        t_term + (d - d_term) / TERMINAL_VY
    }
}

/// Pinned superchat banner: seconds it stays on screen after the latest superchat.
pub const HYPE_WINDOW_S: f32 = 40.0;
/// Hype-train level cap shown on the pinned banner.
pub const HYPE_MAX: u32 = 9;

/// Fraction of the gap to the viewer goal closed per 1/60 s step (rubber band).
const VIEWER_SPRING: f32 = 0.08;
/// Fluctuation amplitude as a fraction of the target; the walk is smoothed so the
/// count wobbles instead of jumping every frame.
const VIEWER_NOISE: f32 = 0.05;

/// Live-viewer target at `height_m`: stretched exponential through the anchors
/// (500 m, 50), (1000 m, ~600), (2000 m, ~20000), floored at 50 below 500 m.
fn viewer_target(height_m: u32) -> f32 {
    (0.268 * (height_m as f32).sqrt() - 2.08).exp().max(50.0)
}

/// What ended the run (DESIGN §7.3.4); exactly one applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathCause {
    /// Fell within 3 s of a Copium Glass decoy pad, or onto one that shattered.
    Glass,
    /// The run ended by an enemy hit (tumble-out).
    Enemy,
    Fell,
}

impl DeathCause {
    pub fn pool(self) -> danmaku::Pool {
        match self {
            DeathCause::Glass => danmaku::Pool::CauseGlass,
            DeathCause::Enemy => danmaku::Pool::CauseEnemy,
            DeathCause::Fell => danmaku::Pool::CauseFell,
        }
    }
}

/// Death context for the after-death chat; several flags can apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeathContext {
    pub height_m: u32,
    /// New personal best this run with a prior best of at least 100 m.
    pub pb: bool,
    /// Final height below 150 m.
    pub short: bool,
    /// Final height of at least 2,500 m and not a PB.
    pub high: bool,
    pub cause: DeathCause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loadout {
    pub character: &'static str,
    pub hat: &'static str,
    pub trail: &'static str,
    pub skin: &'static str,
    pub background: &'static str,
    /// Character level (dupe pulls) — gates the skill boost at level 3.
    pub level: u32,
    /// Selected outfit (0 = default; 1/2 need levels 2/5).
    pub outfit: u8,
}

/// Pinned superchat banner + hype train (DESIGN §7.3.1): latest payout, train level,
/// seconds left on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hype {
    pub amount: u32,
    pub level: u32,
    pub t_left: f32,
}

#[derive(Default, Clone, Debug)]
pub struct GameInput {
    /// -1..1 (keyboard: left/right; touch zones/drag/tilt resolved by app per DESIGN §13).
    pub steer: f32,
    /// Logical x when DRAG steering is active (game eases toward it).
    pub drag_target_x: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum GameEvent {
    Sfx(Sfx),
    MoneyGained(u32),
    Shake(f32, f32),
    Died,
}

pub struct GameState {
    pub loadout: Loadout,
    pub perk: Perk,
    pub tune: Tuning,
    pub player: Player,
    pub platforms: Vec<Platform>,
    pub pickups: Vec<Pickup>,
    pub enemies: Vec<Enemy>,
    pub particles: Particles,
    generator: Generator,
    rng: Rng,
    pub cam_top: f32,
    pub time: f32,
    max_climb: f32,
    stats: RunStats,
    pad_streak: u32,
    /// Landings in a row on pads not landed on before this run (fresh-pad streak).
    fresh_streak: u32,
    /// Consecutive used-pad landings that cracked the combo instead of resetting it;
    /// cleared by a fresh-pad landing or a spring bounce.
    combo_cracks: u32,
    shield_hits: u8,
    shield_broken_t: Option<f32>,
    /// When the current shield was equipped (start, pickup, or regen); used to
    /// detect a quick loss (< 10 s) for the Shield Quick Loss chat trigger.
    shield_equipped_t: Option<f32>,
    shield_regen_used: bool,
    safe_mode_used: bool,
    best_m: u32,
    trail_t: f32,
    chat: Danmaku,
    hint_t: f32,
    steered: bool,
    over: bool,
    /// Last pad kind touched and when (DESIGN §7.3.4 Glass cause).
    last_touch: Option<(PlatformKind, f32)>,
    enemy_death: bool,
    death: Option<DeathContext>,
    /// Displayed live-viewer count; rubber-bands around `viewer_target(height_m)`.
    viewers_f: f32,
    /// Smoothed random wobble on top of the target.
    viewer_noise: f32,
    peak_viewers: u32,
    /// Special event (DESIGN §2.7) currently forcing the generator, if any.
    event: Option<ActiveEvent>,
    /// Next height at which an event trigger roll happens (one per screen).
    event_roll_m: u32,
    /// No new event may start before this height (post-event quiet stretch).
    event_cooldown_until_m: u32,
    /// Money Rush event: time accumulator for the forced-superchat ticks.
    money_rush_t: f32,
    /// Pinned superchat banner + hype train, if a superchat paid out recently.
    hype: Option<Hype>,
    /// The run can no longer be saved (docs/chat-triggers.md "Doomed"); latched once per
    /// run for the once-per-run chat trigger. `doomed_t` drives the screen darkening and
    /// tracks the current condition with a fade (see `doomed_alpha`).
    doomed: bool,
    doomed_t: f32,
    /// The current doomed verdict was a soft-lock (reachable set closed below the
    /// frontier) rather than an unreachable fall; only this case raises the camera. Held
    /// between slow BFS checks.
    soft_locked: bool,
    /// Fixed steps left before the soft-lock BFS runs again (see `SOFT_LOCK_CHECK_STEPS`).
    soft_lock_steps: u32,
    /// Seconds the camera has been rising under a soft-lock (starts after the grace).
    rise_t: f32,
}

impl GameState {
    pub fn new(loadout: Loadout, seed: u64) -> Self {
        let perk = content::character(loadout.character)
            .map(|c| c.perk)
            .unwrap_or(Perk::ComfyVibes);
        let tune = Tuning::for_perk_at(perk, loadout.level);
        let mut player = Player::new(Vec2::new(240.0, FLOOR_Y));
        player.shield = tune.start_shield;
        let shield_hits = if tune.start_shield {
            tune.shield_hits
        } else {
            0
        };
        let mut g = GameState {
            loadout,
            perk,
            tune,
            player,
            platforms: Generator::initial_platforms(),
            pickups: Vec::new(),
            enemies: Vec::new(),
            particles: Particles::default(),
            generator: Generator::new(seed, tune.ghost_bounces),
            rng: Rng::new(seed ^ 0x5EED_F00D),
            cam_top: 0.0,
            time: 0.0,
            max_climb: 0.0,
            stats: RunStats::default(),
            pad_streak: 0,
            fresh_streak: 0,
            combo_cracks: 0,
            shield_hits,
            shield_broken_t: None,
            shield_equipped_t: if tune.start_shield { Some(0.0) } else { None },
            shield_regen_used: false,
            safe_mode_used: false,
            best_m: 0,
            trail_t: 0.0,
            chat: Danmaku::new(seed ^ 0xC4A7_D4A3),
            hint_t: 0.0,
            steered: false,
            over: false,
            last_touch: None,
            enemy_death: false,
            death: None,
            viewers_f: viewer_target(0),
            viewer_noise: 0.0,
            peak_viewers: viewer_target(0) as u32,
            event: None,
            event_roll_m: EVENT_MIN_M,
            event_cooldown_until_m: 0,
            money_rush_t: 0.0,
            hype: None,
            doomed: false,
            doomed_t: 0.0,
            soft_locked: false,
            soft_lock_steps: 0,
            rise_t: 0.0,
        };
        g.generate();
        crate::render::background::begin_run(loadout.background, g.cam_top);
        g.chat.set_background(loadout.background);
        // Busy Bee: +50% superchat chance (DESIGN §7.3.1).
        g.chat
            .set_superchat_boost(if perk == Perk::BusyBee { 1.5 } else { 1.0 });
        g
    }

    /// Optional: personal best shown under the distance in the HUD.
    pub fn set_best_m(&mut self, best: u32) {
        self.best_m = best;
    }

    /// Danmaku chat plus the session's recently used lines, which the app takes back
    /// with `take_chat_memory` when the run is dropped.
    pub fn set_chat(&mut self, memory: ChatMemory) {
        self.chat.set_memory(memory);
    }

    pub fn take_chat_memory(&mut self) -> ChatMemory {
        self.chat.take_memory()
    }

    /// Queue a chat burst right away (debug screenshots).
    pub fn chat_burst(&mut self, pool: danmaku::Pool) {
        self.chat.burst_direct(pool);
    }

    /// After-death chat keeps ticking while the game-over screen is up.
    pub fn chat_update_after_death(&mut self, dt: f32) {
        self.chat.update(dt, self.height_m(), self.best_m);
        self.tick_hype(dt);
    }

    /// Pinned superchat banner (amount, hype-train level, seconds left), if on screen.
    pub fn hype(&self) -> Option<Hype> {
        self.hype
    }

    /// A superchat paid out: pin/refresh the banner and grow the hype train.
    fn note_superchat(&mut self, n: u32) {
        match &mut self.hype {
            Some(h) => {
                h.amount = n;
                h.level = (h.level + 1).min(HYPE_MAX);
                h.t_left = HYPE_WINDOW_S;
            }
            None => {
                self.hype = Some(Hype {
                    amount: n,
                    level: 1,
                    t_left: HYPE_WINDOW_S,
                });
            }
        }
    }

    /// Count the banner timer down; unpin it once the window lapses.
    fn tick_hype(&mut self, dt: f32) {
        if let Some(h) = &mut self.hype {
            h.t_left -= dt;
            if h.t_left <= 0.0 {
                self.hype = None;
            }
        }
    }

    /// Draw only the danmaku band (the app redraws it over the dimmed playfield).
    pub fn draw_chat(&self, fonts: &Fonts) {
        danmaku::draw(&self.chat, fonts);
    }

    /// `RUN IT BACK`: the death chat is cleared instantly.
    pub fn clear_chat(&mut self) {
        self.chat.clear();
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    pub fn stats(&self) -> RunStats {
        let mut s = self.stats;
        s.height_m = self.height_m();
        s.run_seconds = self.time as u32;
        s.chat_messages = self.chat.message_count();
        s
    }

    pub fn height_m(&self) -> u32 {
        (self.max_climb / 10.0).floor() as u32
    }

    /// Displayed Live Viewers: the rubber-banded value, not the raw height scaling.
    pub fn viewers(&self) -> u32 {
        self.viewers_f.max(1.0) as u32
    }

    /// Highest viewer count seen this run (game-over "Peak Viewers").
    pub fn peak_viewers(&self) -> u32 {
        self.peak_viewers
    }

    /// One rubber-band step: spring the displayed count toward the height target
    /// plus a smoothed random wobble, so it fluctuates but converges.
    fn update_viewers(&mut self) {
        let target = viewer_target(self.height_m()) + self.stats.enemies_defeated as f32 * 15.0;
        self.viewer_noise = (self.viewer_noise
            + self.rng.range_f32(-1.0, 1.0) * target * VIEWER_NOISE * 0.5)
            * 0.90;
        let goal = (target + self.viewer_noise).max(1.0);
        self.viewers_f += (goal - self.viewers_f) * VIEWER_SPRING;
        self.peak_viewers = self.peak_viewers.max(self.viewers_f as u32);
    }

    pub fn money(&self) -> u32 {
        self.stats.superchat_money
    }

    fn seed(&mut self) -> u32 {
        self.rng.next_u32()
    }

    fn generate(&mut self) {
        let mut out = Spawns {
            platforms: &mut self.platforms,
            pickups: &mut self.pickups,
            enemies: &mut self.enemies,
        };
        // No new enemies while a flight boost (Spurt/Halo) is active.
        self.generator
            .fill(self.cam_top, self.player.power.is_some(), &mut out);
    }

    /// Exactly one fixed 1/60 s step.
    pub fn update(&mut self, input: &GameInput) -> Vec<GameEvent> {
        let mut ev = Vec::new();
        self.time += DT;
        self.particles.update();
        self.tick_hype(DT);
        if self.over {
            return ev;
        }
        self.hint_t += DT;
        if input.steer.abs() > 0.05 || input.drag_target_x.is_some() {
            self.steered = true;
        }

        let steer = self.player.steer_input(input.steer, input.drag_target_x);
        self.player.step_horizontal(steer, &self.tune);
        let prev_feet = self.player.pos.y;
        self.player.step_vertical();
        self.player.step_visuals();

        for p in &mut self.platforms {
            p.update();
        }
        let alive = self.player.tumble.is_none();
        if alive && self.player.power.is_none() && self.player.vel.y > 0.0 {
            self.land(prev_feet, &mut ev);
        }
        for e in &mut self.enemies {
            e.update();
        }
        if alive {
            self.enemy_contacts(prev_feet, &mut ev);
            self.collect_pickups(&mut ev);
        }
        self.power_fx();
        self.update_shield_regen();
        self.update_camera();
        self.update_viewers();
        self.chat.set_viewers(self.viewers());
        self.chat.set_combo(self.fresh_streak);
        self.chat.update(DT, self.height_m(), self.best_m);
        // Superchats are the only in-run money (DESIGN §7.3.1): each one pays out on spawn.
        for (amount, y) in self.chat.take_superchat_spawns() {
            let n = amount + self.tune.superchat_bonus;
            self.stats.superchats += 1;
            self.stats.top_superchat = self.stats.top_superchat.max(n);
            ev.push(GameEvent::Sfx(Sfx::Superchat));
            self.gain_money(n, Vec2::new(466.0, y), &mut ev);
            self.note_superchat(n);
        }
        self.spawn_trail();
        self.update_event(&mut ev);
        self.generate();
        self.cull();
        self.update_doomed();
        self.check_death(&mut ev);
        ev
    }

    /// Special events (DESIGN §2.7): one rare roll per screen above 1,000 m starts a
    /// gauntlet; when the climb passes its duration the event completes with a surge of
    /// superchats. Must run before `generate` so new pads follow the active theme.
    fn update_event(&mut self, ev: &mut Vec<GameEvent>) {
        let h = self.height_m();
        if let Some(active) = self.event {
            if active.finished(h) {
                self.event = None;
                self.generator.set_event(None);
                self.event_cooldown_until_m = h + EVENT_COOLDOWN_M;
                self.event_roll_m = (h / SCREEN_M + 1) * SCREEN_M;
                self.chat.superchat_surge(EVENT_SURGE_LINES);
                self.particles.popup(
                    self.player.center() - Vec2::new(0.0, 60.0),
                    "EVENT CLEAR!",
                    pal::GOLD,
                );
                ev.push(GameEvent::Sfx(Sfx::Superchat));
                return;
            }
            if active.kind == EventKind::MoneyRush {
                self.money_rush_t += DT;
                while self.money_rush_t >= MONEY_RUSH_TICK_S {
                    self.money_rush_t -= MONEY_RUSH_TICK_S;
                    self.chat.superchat_surge(MONEY_RUSH_PER_TICK);
                }
            }
            return;
        }
        if h < EVENT_MIN_M || h < self.event_cooldown_until_m || h < self.event_roll_m {
            return;
        }
        self.event_roll_m = (h / SCREEN_M + 1) * SCREEN_M;
        if !self.rng.chance(EVENT_ROLL_CHANCE) {
            return;
        }
        let kind = EventKind::roll(&mut self.rng);
        self.generator.set_event(Some(kind));
        self.chat.event_burst(3);
        self.particles.popup(
            self.player.center() - Vec2::new(0.0, 60.0),
            kind.label(),
            kind.glow(),
        );
        ev.push(GameEvent::Sfx(Sfx::PowerupStart));
        self.event = Some(ActiveEvent::new(kind, &mut self.rng, h));
    }

    /// The running special event as `(kind, progress 0..1)` for the screen glow.
    pub fn active_event(&self) -> Option<(EventKind, f32)> {
        self.event.map(|a| (a.kind, a.progress(self.height_m())))
    }

    /// The run can no longer be saved (docs/chat-triggers.md "Doomed"); latched once per run.
    pub fn doomed(&self) -> bool {
        self.doomed
    }

    /// Screen-darkening overlay alpha: `doomed_t` fades in over `DOOMED_FADE_S` while the
    /// doomed condition holds and back out when a rescue is reachable again.
    pub fn doomed_alpha(&self) -> f32 {
        (self.doomed_t / DOOMED_FADE_S) * DOOMED_ALPHA
    }
}

fn crosses(prev_feet: f32, feet: f32, top: f32) -> bool {
    prev_feet <= top + LANDING_SLACK && feet >= top
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

impl GameState {
    fn player_rect(&self) -> Rect {
        let p = &self.player;
        Rect::new(p.pos.x - HITBOX_W / 2.0, p.top(), HITBOX_W, HITBOX_H)
    }

    /// Does the hitbox (or its wrap ghost) overlap the horizontal span `lo..hi`?
    fn overlaps_x(&self, lo: f32, hi: f32) -> bool {
        let x = self.player.pos.x;
        [x, x + 480.0, x - 480.0]
            .iter()
            .any(|cx| cx + HITBOX_W / 2.0 > lo && cx - HITBOX_W / 2.0 < hi)
    }

    fn land(&mut self, prev_feet: f32, ev: &mut Vec<GameEvent>) {
        let feet = self.player.pos.y;
        let mut hits: Vec<(f32, usize, bool)> = Vec::new();
        for (i, p) in self.platforms.iter().enumerate() {
            if !p.solid() {
                continue;
            }
            if let Some(sx) = p.spring_x() {
                let top = p.y - SPRING_H;
                if crosses(prev_feet, feet, top)
                    && self.overlaps_x(sx - SPRING_HALF_W, sx + SPRING_HALF_W)
                {
                    hits.push((top, i, true));
                }
            }
            let half = platforms::PAD_W / 2.0;
            if crosses(prev_feet, feet, p.y) && self.overlaps_x(p.x - half, p.x + half) {
                hits.push((p.y, i, false));
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (top, i, spring) in hits {
            let kind = self.platforms[i].kind;
            // Glass Gauntlet pads bounce once like a normal pad, then shatter.
            if !spring && kind == PlatformKind::Breakable && self.platforms[i].bounce_then_break {
                self.player.pos.y = top;
                self.last_touch = Some((kind, self.time));
                self.count_fresh_landing(i);
                self.shatter_glass(i);
                self.player.bounce(self.tune.jump_vy);
                ev.push(GameEvent::Sfx(Sfx::Jump));
                ev.push(GameEvent::Sfx(Sfx::BreakPad));
                return;
            }
            if !spring && kind == PlatformKind::Breakable && self.perk == Perk::GlassCharm {
                self.player.bounce(GLASS_CHARM_VY);
                self.count_fresh_landing(i);
                self.shatter_glass(i);
                ev.push(GameEvent::Sfx(Sfx::Jump));
                ev.push(GameEvent::Sfx(Sfx::BreakPad));
                return;
            }
            if !spring && kind == PlatformKind::Breakable {
                self.shatter_glass(i);
                self.last_touch = Some((kind, self.time));
                ev.push(GameEvent::Sfx(Sfx::BreakPad));
                continue;
            }
            self.player.pos.y = top;
            self.last_touch = Some((kind, self.time));
            if spring {
                // A bunny bounce always extends the combo, even when the pad
                // underneath was already landed on this run.
                self.fresh_streak = (self.fresh_streak + 1).min(COMBO_MAX);
                self.combo_cracks = 0;
                self.note_combo_milestone();
            } else {
                self.count_fresh_landing(i);
            }
            if top < FLOOR_Y && top - self.cam_top > NEAR_DEATH_SCREEN_Y {
                self.chat.event(ChatEvent::NearDeath);
            }
            let feet_pos = self.player.pos;
            let seed = self.seed();
            self.particles.jump_dust(feet_pos, seed);
            if spring {
                self.player.bounce(self.tune.spring_vy);
                if let Some(s) = &mut self.platforms[i].spring {
                    s.anim = 0.0;
                }
                self.stats.springs_hit += 1;
                self.chat.event(ChatEvent::Boost);
                ev.push(GameEvent::Sfx(Sfx::Spring));
                ev.push(GameEvent::Shake(3.0, 0.10));
                self.particles
                    .burst(feet_pos, 8, 220.0, 9.0, pal::LIME, Shape::Star, 0.5, seed);
                self.particles
                    .popup(feet_pos - Vec2::new(0.0, 50.0), "BOING!", rgb(0x65A30D));
                return;
            }
            match kind {
                PlatformKind::Zipline => {
                    self.player.bounce(self.tune.zipline_vy);
                    self.player.flip = FLIP_TIME;
                    self.chat.event(ChatEvent::Boost);
                    ev.push(GameEvent::Sfx(Sfx::Zipline));
                    ev.push(GameEvent::Shake(3.0, 0.10));
                }
                PlatformKind::Ghost => {
                    self.player.bounce(self.tune.jump_vy);
                    ev.push(GameEvent::Sfx(Sfx::Jump));
                    let p = &mut self.platforms[i];
                    p.bounces_left = p.bounces_left.saturating_sub(1);
                    if p.bounces_left == 0 {
                        p.vanish = Some(0.0);
                        ev.push(GameEvent::Sfx(Sfx::GhostPad));
                    }
                }
                _ => {
                    self.player.bounce(self.tune.jump_vy);
                    ev.push(GameEvent::Sfx(Sfx::Jump));
                }
            }
            self.track_sketch_pad(kind, ev);
            return;
        }
    }

    /// Fresh-pad streak (docs/chat-triggers.md "Fresh-pad streak rules"): a bounce off a
    /// pad not landed on this run extends the combo. Landing on a used pad cracks the combo
    /// while it is pink or better (the streak holds) and only resets it to 0 once the
    /// consecutive reuses outnumber the tier's cracks ([`combo_crack_allowance`]).
    /// Capped at [`COMBO_MAX`]. Spring (bunny) bounces bypass this and always extend.
    fn count_fresh_landing(&mut self, i: usize) {
        if self.platforms[i].used {
            if self.combo_cracks < combo_crack_allowance(self.fresh_streak) {
                self.combo_cracks += 1;
            } else {
                self.fresh_streak = 0;
                self.combo_cracks = 0;
            }
        } else {
            self.platforms[i].used = true;
            self.fresh_streak = (self.fresh_streak + 1).min(COMBO_MAX);
            self.combo_cracks = 0;
            self.note_combo_milestone();
        }
    }

    /// Combo milestone: reaching 67 makes the chat surge with SIX SEVEEEEN lines
    /// (docs/chat-triggers.md "Combo 67").
    fn note_combo_milestone(&mut self) {
        if self.fresh_streak == COMBO_SIX_SEVEN {
            self.chat.combo67_surge();
        }
    }

    /// Start the shatter animation and let the chat react. Every glass break triggers a
    /// reaction; the chat gets more agitated with each break in the same run.
    fn shatter_glass(&mut self, i: usize) {
        self.platforms[i].shatter = Some(0.0);
        self.chat.event(ChatEvent::GlassBreak);
    }

    /// Binky: every 5th consecutive Sketch Pad bounce plays the Zipline flip and a heart
    /// burst. Any other landed kind resets the streak.
    fn track_sketch_pad(&mut self, kind: PlatformKind, ev: &mut Vec<GameEvent>) {
        if self.perk != Perk::Binky {
            return;
        }
        if kind != PlatformKind::Normal {
            self.pad_streak = 0;
            return;
        }
        self.pad_streak += 1;
        if self.pad_streak.is_multiple_of(5) {
            self.player.flip = FLIP_TIME;
            let seed = self.seed();
            self.particles.burst(
                self.player.center(),
                6,
                150.0,
                7.0,
                pal::MONEY,
                Shape::Star,
                0.5,
                seed,
            );
            ev.push(GameEvent::Sfx(Sfx::Spring));
        }
    }

    /// Regenerate: a broken Whale Shield returns once, 20 s later.
    fn update_shield_regen(&mut self) {
        if self.perk != Perk::Regenerate || self.player.shield || self.shield_regen_used {
            return;
        }
        let Some(broken) = self.shield_broken_t else {
            return;
        };
        if self.time - broken >= REGEN_SECS {
            self.player.shield = true;
            self.shield_hits = self.tune.shield_hits;
            self.shield_broken_t = None;
            self.shield_equipped_t = Some(self.time);
            self.shield_regen_used = true;
            self.particles.ring(
                self.player.center(),
                30.0,
                pal::with_alpha(pal::MONEY, 0.9),
                0.45,
            );
            self.particles.popup(
                self.player.center() - Vec2::new(0.0, 40.0),
                "SHIELD!",
                rgb(0xCA8A04),
            );
        }
    }

    fn gain_money(&mut self, n: u32, at: Vec2, ev: &mut Vec<GameEvent>) {
        self.stats.superchat_money += n;
        ev.push(GameEvent::MoneyGained(n));
        self.particles.popup(at, format!("+{n}"), rgb(0xDB2777));
    }

    /// Pop enemy `j` (stomp or a perk): rewards + particles; removed by `cull`.
    fn defeat(&mut self, j: usize, ev: &mut Vec<GameEvent>) {
        let (kind, at) = (self.enemies[j].kind, self.enemies[j].center());
        self.enemies[j].dead = true;
        self.stats.enemies_defeated += 1;
        self.chat.event(ChatEvent::EnemyPop);
        ev.push(GameEvent::Sfx(Sfx::EnemyPop));
        let color = match kind {
            EnemyKind::Slime => rgb(0xA78BFA),
            EnemyKind::Cloud => rgb(0x94A3B8),
            EnemyKind::Lag => pal::DANGER,
        };
        let seed = self.seed();
        self.particles
            .burst(at, 10, 200.0, 6.0, color, Shape::Square, 0.45, seed);
        if self.perk == Perk::CostumeParty {
            for (k, candy) in [0xF97316, 0xFEF08A, 0xA855F7, 0xFFFFFF]
                .into_iter()
                .enumerate()
            {
                self.particles.burst(
                    at,
                    2,
                    180.0,
                    3.0,
                    rgb(candy),
                    Shape::Confetti,
                    0.6,
                    seed.wrapping_add(k as u32),
                );
            }
        }
    }

    fn enemy_contacts(&mut self, prev_feet: f32, ev: &mut Vec<GameEvent>) {
        let prect = self.player_rect();
        for j in 0..self.enemies.len() {
            let e = &self.enemies[j];
            if !e.collidable() || e.dead || !overlaps(prect, e.hit_rect()) {
                continue;
            }
            let c = e.center();
            if e.kind.stompable() && self.player.vel.y > 0.0 && prev_feet <= c.y {
                self.player.bounce(self.tune.stomp_vy);
                ev.push(GameEvent::Shake(4.0, 0.14));
                self.stats.enemies_stomped += 1;
                self.defeat(j, ev);
            } else if self.player.invulnerable() {
                continue;
            } else if self.player.shield {
                self.shield_hits = self.shield_hits.saturating_sub(1);
                if self.shield_hits > 0 {
                    self.enemies[j].knock_away(self.player.pos.x);
                    ev.push(GameEvent::Sfx(Sfx::ShieldBreak));
                    ev.push(GameEvent::Shake(2.0, 0.08));
                    continue;
                }
                self.player.shield = false;
                self.shield_broken_t = Some(self.time);
                self.player.invuln = SHIELD_INVULN;
                self.enemies[j].knock_away(self.player.pos.x);
                self.stats.enemies_defeated += 1;
                let quick = self.shield_equipped_t.is_some_and(|t| self.time - t < 10.0);
                self.chat.event(if quick {
                    ChatEvent::ShieldQuickLoss
                } else {
                    ChatEvent::ShieldLost
                });
                self.chat.event(ChatEvent::NearDeath);
                ev.push(GameEvent::Sfx(Sfx::ShieldBreak));
                ev.push(GameEvent::Shake(4.0, 0.15));
                let at = self.player.center();
                let seed = self.seed();
                self.particles
                    .burst(at, 12, 240.0, 7.0, pal::GOLD, Shape::Diamond, 0.5, seed);
                self.particles
                    .popup(at - Vec2::new(0.0, 40.0), "SHIELD!", rgb(0xCA8A04));
            } else {
                self.player.start_tumble();
                self.enemy_death = true;
                ev.push(GameEvent::Sfx(Sfx::GameOver));
                ev.push(GameEvent::Shake(4.0, 0.14));
                return;
            }
        }
    }
}

impl GameState {
    fn collect_pickups(&mut self, ev: &mut Vec<GameEvent>) {
        let prect = self.player_rect();
        let mut got = Vec::new();
        for (i, p) in self.pickups.iter().enumerate() {
            if overlaps(prect, p.hit_rect(self.time)) {
                got.push(i);
            }
        }
        for &i in got.iter().rev() {
            let p = self.pickups.swap_remove(i);
            let at = p.center(self.time);
            match p.kind {
                PickupKind::Shield if self.player.shield => {
                    // Already shielded: the extra orb is simply absorbed.
                }
                PickupKind::Shield => {
                    self.player.shield = true;
                    self.shield_hits = self.tune.shield_hits;
                    self.shield_broken_t = None;
                    self.shield_equipped_t = Some(self.time);
                    self.chat.event(ChatEvent::PowerUp);
                    ev.push(GameEvent::Sfx(Sfx::PowerupStart));
                    self.particles
                        .popup(at - Vec2::new(0.0, 20.0), "SHIELD!", rgb(0xCA8A04));
                }
                PickupKind::Spurt | PickupKind::Halo => {
                    let (kind, total, label) = if p.kind == PickupKind::Spurt {
                        (Flight::Spurt, self.tune.spurt_time, "FINAL SPURT!")
                    } else {
                        (Flight::Halo, self.tune.halo_time, "ECHO HALO!")
                    };
                    self.player.power = Some(Power {
                        kind,
                        left: total,
                        total,
                    });
                    self.chat.event(ChatEvent::PowerUp);
                    ev.push(GameEvent::Sfx(Sfx::PowerupStart));
                    self.particles
                        .popup(at - Vec2::new(0.0, 20.0), label, rgb(0x0E7490));
                }
            }
        }
    }

    /// Flight power-up particles: golden speed lines/sparks or cyan rings every 0.15 s.
    fn power_fx(&mut self) {
        let Some(power) = self.player.power else {
            return;
        };
        let c = self.player.center();
        let seed = self.seed();
        match power.kind {
            Flight::Spurt => {
                let x = c.x + (particles::hash01(seed, 1) - 0.5) * 50.0;
                let y = c.y + (particles::hash01(seed, 2) - 0.2) * 40.0;
                self.particles
                    .streak(Vec2::new(x, y), Vec2::new(0.0, 700.0), pal::GOLD);
                if seed.is_multiple_of(3) {
                    let feet = self.player.pos;
                    self.particles.burst(
                        feet,
                        1,
                        120.0,
                        6.0,
                        pal::GOLD_LIGHT,
                        Shape::Star,
                        0.35,
                        seed,
                    );
                }
            }
            Flight::Halo => {
                let k = (self.time / 0.15).floor();
                if k != ((self.time - DT) / 0.15).floor() {
                    self.particles
                        .ring(c, 34.0, pal::with_alpha(pal::CYAN, 0.9), 0.45);
                }
            }
        }
    }

    fn update_camera(&mut self) {
        self.cam_top = self.cam_top.min(self.player.top() - CAMERA_LEAD);
        if self.player.tumble.is_none() {
            self.max_climb = self.max_climb.max(FLOOR_Y - self.player.pos.y);
        }
    }

    fn spawn_trail(&mut self) {
        if self.player.vel.y < -150.0 && self.player.tumble.is_none() {
            self.trail_t += DT;
            while self.trail_t >= TRAIL_INTERVAL {
                self.trail_t -= TRAIL_INTERVAL;
                let seed = self.seed();
                let at = self.player.pos - Vec2::new(0.0, 6.0);
                self.particles.push_trail(at, seed);
            }
        } else {
            self.trail_t = TRAIL_INTERVAL;
        }
    }

    fn cull(&mut self) {
        let limit = self.cam_top + CULL_BELOW;
        self.platforms.retain(|p| p.y < limit && !p.finished());
        self.pickups.retain(|p| p.pos.y < limit);
        self.enemies.retain(|e| !e.dead && e.pos.y < limit);
    }

    /// Doomed (docs/chat-triggers.md): the `doomed` flag latches once per run (for the
    /// once-per-run chat trigger), while `doomed_t` tracks the *current* condition with a
    /// fade so the screen darkening lifts again if a rescue comes into reach (e.g. a
    /// moving pad swinging over).
    fn update_doomed(&mut self) {
        let (now, soft_lock) = self.doomed_now();
        if now && !self.doomed {
            self.doomed = true;
        }
        self.soft_locked = now && soft_lock;
        if now {
            self.doomed_t = (self.doomed_t + DT).min(DOOMED_FADE_S);
        } else {
            self.doomed_t = (self.doomed_t - DT).max(0.0);
        }
        self.raise_camera_on_soft_lock();
    }

    /// Rising-lava style ending for a soft-lock (owner decision): once the dim has had its
    /// grace, the camera climbs at [`SOFT_LOCK_RISE_SPEED`] until the fall line catches
    /// the player and the normal `Fell` game over fires. Stops as soon as the run is
    /// savable again; the camera never moves back down. `max_climb` is untouched, so the
    /// HUD meter does not jump.
    fn raise_camera_on_soft_lock(&mut self) {
        if !self.soft_locked {
            self.rise_t = 0.0;
            return;
        }
        self.rise_t += DT;
        if self.rise_t >= SOFT_LOCK_GRACE_S {
            self.cam_top -= SOFT_LOCK_RISE_SPEED * DT;
        }
    }

    /// The current doomed verdict as `(doomed, soft_lock)`. Doomed with a flight power-up
    /// never applies, and an unused Safe Mode means the run is still savable.
    ///
    /// Falling: no rescue between the feet and the fall line is reachable in time (the
    /// "unreachable fall" case). Otherwise the bounce graph answers whether the surfaces
    /// in reach form a closed set below the generator frontier (the soft-lock case).
    fn doomed_now(&mut self) -> (bool, bool) {
        if self.over || self.player.power.is_some() {
            return (false, false);
        }
        if self.perk == Perk::SafeMode && !self.safe_mode_used {
            return (false, false);
        }
        if self.player.tumble.is_some() {
            return (true, false);
        }
        if self.player.vel.y > 0.0 && !self.rescue_below_fall_line() {
            return (true, false);
        }
        if self.soft_lock_steps == 0 {
            self.soft_locked = !self.chain_reaches_frontier();
            self.soft_lock_steps = SOFT_LOCK_CHECK_STEPS;
        }
        self.soft_lock_steps -= 1;
        (self.soft_locked, self.soft_locked)
    }

    /// Is any surface reachable between the feet and the fall line while falling? Rescues
    /// are solid pads (glass decoys excluded, ghost pads only while bounces remain),
    /// springs and stompable enemies.
    fn rescue_below_fall_line(&self) -> bool {
        let feet = self.player.pos.y;
        // The run ends when the player's *top* passes the fall line, so a rescue below
        // the fall line is still landable until the feet pass `fall_y + HITBOX_H`.
        let fall_y = self.cam_top + FALL_LINE + HITBOX_H + LANDING_SLACK;
        for p in &self.platforms {
            if !p.solid() || p.kind == PlatformKind::Breakable {
                continue;
            }
            let half = platforms::PAD_W / 2.0;
            if self.rescue_in_band(p.y, feet, fall_y, p.x - half, p.x + half, p.speed) {
                return true;
            }
            if let Some(sx) = p.spring_x() {
                let top = p.y - SPRING_H;
                if self.rescue_in_band(
                    top,
                    feet,
                    fall_y,
                    sx - SPRING_HALF_W,
                    sx + SPRING_HALF_W,
                    0.0,
                ) {
                    return true;
                }
            }
        }
        for e in &self.enemies {
            if e.dead || !e.collidable() || !e.kind.stompable() {
                continue;
            }
            let r = e.hit_rect();
            if self.rescue_in_band(r.y, feet, fall_y, r.x, r.x + r.w, 0.0) {
                return true;
            }
        }
        false
    }

    /// Can the climb continue? A BFS over the landable surfaces currently in the world,
    /// starting from what the current motion can still touch, must reach a surface within
    /// [`SOFT_LOCK_PROGRESS_PX`] of the highest generated pad. The generator keeps a
    /// guaranteed reachable chain ahead of the camera, so a reachable surface near that
    /// frontier means the path up is still open; a reachable set that stays a screen or
    /// more below it can only loop on itself. Runs on a slow timer (see
    /// [`SOFT_LOCK_CHECK_STEPS`]), with stack buffers only.
    fn chain_reaches_frontier(&self) -> bool {
        let mut nodes = [Landable::EMPTY; MAX_LANDABLES];
        let count = self.fill_landables(&mut nodes);
        let nodes = &nodes[..count];
        let Some(top) = nodes.iter().map(|n| n.top).reduce(f32::min) else {
            return false;
        };
        let goal_y = top + SOFT_LOCK_PROGRESS_PX;
        let fall_y = self.cam_top + FALL_LINE + HITBOX_H + LANDING_SLACK;

        let mut reached = [false; MAX_LANDABLES];
        let mut queue = [0usize; MAX_LANDABLES];
        let mut head = 0;
        let mut tail = 0;
        for (i, n) in nodes.iter().enumerate() {
            if self.touchable(n, fall_y) {
                reached[i] = true;
                queue[tail] = i;
                tail += 1;
            }
        }
        while head < tail {
            let a = nodes[queue[head]];
            head += 1;
            if a.top <= goal_y {
                return true;
            }
            for (j, b) in nodes.iter().enumerate() {
                if !reached[j] && self.nodes_link(&a, b, fall_y) {
                    reached[j] = true;
                    queue[tail] = j;
                    tail += 1;
                }
            }
        }
        false
    }

    /// Fill `out` with every surface the player can launch from right now. Moving pads
    /// and clouds get their whole travel range as their span.
    fn fill_landables(&self, out: &mut [Landable; MAX_LANDABLES]) -> usize {
        let pad_half = platforms::PAD_W / 2.0;
        let mut n = 0;
        let mut push = |node: Landable| {
            if n < MAX_LANDABLES {
                out[n] = node;
                n += 1;
            }
        };
        for p in &self.platforms {
            if !p.solid() {
                continue;
            }
            let launch_vy = match p.kind {
                // Glass Gauntlet pads bounce once before shattering, so they still carry
                // the guaranteed path upward; ordinary decoys do not.
                PlatformKind::Breakable if p.bounce_then_break => self.tune.jump_vy,
                PlatformKind::Breakable => continue,
                PlatformKind::Zipline => self.tune.zipline_vy,
                PlatformKind::Ghost if p.bounces_left == 0 => continue,
                _ => self.tune.jump_vy,
            };
            let moving = p.kind == PlatformKind::Moving;
            let (x_lo, x_hi) = if moving {
                (
                    platforms::MOVE_MIN_X - pad_half,
                    platforms::MOVE_MAX_X + pad_half,
                )
            } else {
                (p.x - pad_half, p.x + pad_half)
            };
            push(Landable {
                top: p.y,
                x_lo,
                x_hi,
                launch_vy,
            });
            if let Some(sx) = p.spring_x() {
                let (lo, hi) = if moving {
                    (
                        platforms::MOVE_MIN_X - SPRING_HALF_W,
                        platforms::MOVE_MAX_X + SPRING_HALF_W,
                    )
                } else {
                    (sx - SPRING_HALF_W, sx + SPRING_HALF_W)
                };
                push(Landable {
                    top: p.y - SPRING_H,
                    x_lo: lo,
                    x_hi: hi,
                    launch_vy: self.tune.spring_vy,
                });
            }
        }
        for e in &self.enemies {
            if e.dead || !e.collidable() || !e.kind.stompable() {
                continue;
            }
            let r = e.hit_rect();
            let (lo, hi) = if e.kind == EnemyKind::Cloud {
                (
                    entities::CLOUD_MIN_X - r.w / 2.0,
                    entities::CLOUD_MAX_X + r.w / 2.0,
                )
            } else {
                (r.x, r.x + r.w)
            };
            push(Landable {
                top: r.y,
                x_lo: lo,
                x_hi: hi,
                launch_vy: self.tune.stomp_vy,
            });
        }
        n
    }

    /// First hop: can the player still touch `n` from where they are now? The remaining
    /// rise is limited by the current upward speed, and the horizontal reach by the time
    /// until the flight comes back down to that height.
    fn touchable(&self, n: &Landable, fall_y: f32) -> bool {
        if n.top >= fall_y {
            return false;
        }
        let rise = self.player.pos.y - n.top;
        if rise > self.apex(self.player.vel.y) - SOFT_LOCK_MARGIN {
            return false;
        }
        let Some(t) = airtime(rise, self.player.vel.y) else {
            return false;
        };
        let reach = self.tune.max_speed * t + SOFT_LOCK_X_SLACK;
        let x = self.player.pos.x;
        [0.0, 480.0, -480.0].iter().any(|off| {
            span_gap(
                x - HITBOX_W / 2.0 + off,
                x + HITBOX_W / 2.0 + off,
                n.x_lo,
                n.x_hi,
            ) <= reach
        })
    }

    /// One hop: from `a`'s launch, `b` must sit at most the apex above `a` (minus the
    /// margin) and above the fall line, and its span must be within the horizontal reach
    /// during the flight, wrap included.
    fn nodes_link(&self, a: &Landable, b: &Landable, fall_y: f32) -> bool {
        if b.top >= fall_y {
            return false;
        }
        let rise = a.top - b.top;
        if rise > self.apex(a.launch_vy) - SOFT_LOCK_MARGIN {
            return false;
        }
        // Jumping up to `b`, the flight reaches its height on the way up; dropping to it,
        // on the way down.
        let t = match airtime(rise, a.launch_vy) {
            Some(t) => t,
            None => return false,
        };
        let reach = self.tune.max_speed * t + SOFT_LOCK_X_SLACK;
        [0.0, 480.0, -480.0]
            .iter()
            .any(|off| span_gap(a.x_lo + off, a.x_hi + off, b.x_lo, b.x_hi) <= reach)
    }

    fn apex(&self, vy: f32) -> f32 {
        let vy = vy.abs();
        vy * vy / (2.0 * GRAVITY)
    }

    /// Is a rescue with top surface `top` and horizontal span `lo..hi` between `feet` and
    /// the death line, and reachable in the time left? Horizontal reach is max speed times
    /// the fall time plus a small slack; a moving pad sweeps `speed * t` sideways meanwhile.
    fn rescue_in_band(
        &self,
        top: f32,
        feet: f32,
        fall_y: f32,
        lo: f32,
        hi: f32,
        speed: f32,
    ) -> bool {
        if !(top > feet && top < fall_y) {
            return false;
        }
        let t = fall_time(top - feet, self.player.vel.y);
        let reach = self.tune.max_speed * t + RESCUE_SLACK;
        let sweep = speed * t;
        let x = self.player.pos.x;
        [x, x + 480.0, x - 480.0].iter().any(|cx| {
            let gap = (lo - sweep - (cx + HITBOX_W / 2.0))
                .max((cx - HITBOX_W / 2.0) - (hi + sweep))
                .max(0.0);
            gap <= reach
        })
    }

    fn check_death(&mut self, ev: &mut Vec<GameEvent>) {
        if self.player.top() > self.cam_top + FALL_LINE {
            if self.try_safe_mode(ev) {
                return;
            }
            if self.player.tumble.is_none() {
                ev.push(GameEvent::Sfx(Sfx::GameOver));
            }
            ev.push(GameEvent::Died);
            self.over = true;
            self.end_chat();
        }
    }

    /// Safe Mode: the first fall off the bottom relaunches the player from the bottom edge
    /// instead of ending the run. Returns true when it fired.
    fn try_safe_mode(&mut self, ev: &mut Vec<GameEvent>) -> bool {
        if self.perk != Perk::SafeMode || self.safe_mode_used {
            return false;
        }
        self.safe_mode_used = true;
        self.player.pos.y = self.cam_top + FALL_LINE - 8.0 + HITBOX_H;
        self.player.pos.x = self.player.pos.x.clamp(16.0, 464.0);
        self.player.vel.y = 0.0;
        self.player.tumble = None;
        self.player.power = None;
        self.player.bounce(self.tune.spring_vy);
        self.player.invuln = 1.0;
        let seed = self.seed();
        self.particles.burst(
            self.player.center(),
            14,
            240.0,
            7.0,
            pal::CYAN,
            Shape::Diamond,
            0.5,
            seed,
        );
        self.particles.popup(
            self.player.center() - Vec2::new(0.0, 40.0),
            "REBOOT!",
            rgb(0x0E7490),
        );
        ev.push(GameEvent::Sfx(Sfx::Spring));
        ev.push(GameEvent::Shake(3.0, 0.10));
        true
    }

    /// Start the after-death stream exactly once (also used by `--shot-screen`).
    pub fn end_chat(&mut self) {
        if self.death.is_some() {
            return;
        }
        let ctx = self.context();
        self.death = Some(ctx);
        self.chat.end_run(ctx);
    }

    /// `--shot-screen` helper: pretend the run reached `m` meters.
    pub fn shot_height(&mut self, m: u32) {
        self.max_climb = m as f32 * 10.0;
    }

    /// Death context for the after-death chat (DESIGN §7.3.4), computed once.
    pub fn context(&self) -> DeathContext {
        let height_m = self.height_m();
        let pb = self.best_m >= 100 && height_m > self.best_m;
        let glass = self
            .last_touch
            .is_some_and(|(k, t)| k == PlatformKind::Breakable && self.time - t <= 3.0);
        let cause = if glass {
            DeathCause::Glass
        } else if self.enemy_death {
            DeathCause::Enemy
        } else {
            DeathCause::Fell
        };
        DeathContext {
            height_m,
            pb,
            short: height_m < 150,
            high: height_m >= 2500 && !pb,
            cause,
        }
    }

    pub fn death_context(&self) -> Option<DeathContext> {
        self.death
    }

    pub fn touch_hint_alpha(&self) -> f32 {
        if self.steered {
            return 0.0;
        }
        (1.0 - (self.hint_t / TOUCH_HINT_TIME)).clamp(0.0, 1.0)
    }

    pub fn best_m(&self) -> u32 {
        self.best_m.max(self.height_m())
    }

    /// Playfield + in-game HUD (no pause / game-over overlays).
    pub fn draw(&self, fonts: &Fonts, show_touch_hud: bool) {
        sprites::draw_world(self, fonts);
        hud::draw_hud(self, fonts);
        hud::draw_hype(self, fonts);
        if show_touch_hud {
            hud::draw_touch_hud(self);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOADOUT: Loadout = Loadout {
        character: "mochi_tan",
        hat: "none",
        trail: "ink_dust",
        skin: "sketchbook_mint",
        background: "sketchbook_page",
        level: 1,
        outfit: 0,
    };

    fn with_char(character: &'static str) -> GameState {
        GameState::new(
            Loadout {
                character,
                ..LOADOUT
            },
            3,
        )
    }

    #[test]
    fn viewer_target_matches_height_anchors() {
        assert_eq!(viewer_target(0), 50.0, "floored at 50 below 500 m");
        assert_eq!(viewer_target(499), 50.0);
        assert!((viewer_target(500) - 50.0).abs() <= 2.0);
        assert!((viewer_target(1000) - 600.0).abs() <= 30.0);
        assert!((viewer_target(2000) - 20000.0).abs() <= 1000.0);
        assert!(viewer_target(2000) > viewer_target(1000));
        assert!(viewer_target(1000) > viewer_target(500));
    }

    #[test]
    fn viewers_rubber_band_to_height_target() {
        let mut g = with_char("mochi_tan");
        g.max_climb = 20_000.0; // 2000 m
        let target = viewer_target(2000);
        for _ in 0..600 {
            g.update_viewers(); // converge from the starting 20
        }
        let mut samples = Vec::new();
        for _ in 0..120 {
            g.update_viewers();
            samples.push(g.viewers());
        }
        let last = *samples.last().unwrap() as f32;
        assert!(
            (last - target).abs() / target < 0.10,
            "displayed {last} should converge to target {target}"
        );
        let min = *samples.iter().min().unwrap() as f32;
        let max = *samples.iter().max().unwrap() as f32;
        assert!(max > min, "viewer count should fluctuate");
        assert!(min > target * 0.8 && max < target * 1.25);
        assert!(g.peak_viewers() >= *samples.iter().max().unwrap());
        assert!((g.peak_viewers() as f32) < target * 1.25);
    }

    /// Clear the world and put one pad (optionally with a spring) under the player.
    fn single_pad(g: &mut GameState, kind: PlatformKind, spring: bool) {
        g.platforms.clear();
        g.pickups.clear();
        g.enemies.clear();
        let mut p = Platform::new(kind, 240.0, FLOOR_Y);
        if spring {
            p.spring = Some(platforms::Spring {
                offset: 0.0,
                anim: 1.0,
            });
        }
        g.platforms.push(p);
        g.player.pos = Vec2::new(240.0, FLOOR_Y - 30.0);
        g.player.vel = Vec2::ZERO;
    }

    /// Climb (px) from the first bounce to the apex.
    fn apex_after_bounce(g: &mut GameState) -> f32 {
        let input = GameInput::default();
        for _ in 0..120 {
            g.update(&input);
            if g.player.vel.y < 0.0 {
                break;
            }
        }
        let start = g.player.pos.y;
        let mut min = start;
        while g.player.vel.y < 0.0 {
            g.update(&input);
            min = min.min(g.player.pos.y);
        }
        start - min
    }

    #[test]
    fn normal_bounce_reaches_design_apex() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        let h = apex_after_bounce(&mut g);
        assert!((h - 152.3).abs() < 3.0, "apex {h}");
    }

    #[test]
    fn first_step_bounces_off_starting_floor() {
        let mut g = with_char("mochi_tan");
        let ev = g.update(&GameInput::default());
        assert!(ev.contains(&GameEvent::Sfx(Sfx::Jump)));
        assert_eq!(g.player.vel.y, -730.0);
    }

    #[test]
    fn spring_launches_higher_than_normal() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, true);
        let h = apex_after_bounce(&mut g);
        assert!((h - 453.6).abs() < 6.0, "spring apex {h}");
        assert_eq!(g.stats().springs_hit, 1);
    }

    #[test]
    fn zipline_and_double_bark() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Zipline, false);
        let base = apex_after_bounce(&mut g);
        assert!((base - 315.0).abs() < 6.0, "zipline apex {base}");
        let mut g = with_char("twin_wan");
        single_pad(&mut g, PlatformKind::Zipline, false);
        let boosted = apex_after_bounce(&mut g);
        assert!((boosted / base - 1.15).abs() < 0.02, "{boosted} vs {base}");
    }

    #[test]
    fn breakable_does_not_bounce() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Breakable, false);
        let mut broke = false;
        for _ in 0..30 {
            broke |= g
                .update(&GameInput::default())
                .contains(&GameEvent::Sfx(Sfx::BreakPad));
        }
        assert!(broke);
        assert!(g.player.vel.y > 0.0 && g.player.pos.y > FLOOR_Y);
    }

    #[test]
    fn every_glass_break_makes_the_chat_react() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Breakable, false);
        let mut broke = false;
        for _ in 0..30 {
            if g.update(&GameInput::default())
                .contains(&GameEvent::Sfx(Sfx::BreakPad))
            {
                broke = true;
                break;
            }
        }
        assert!(broke);
        // The reaction is queued with no delay, so the next step releases it.
        g.update(&GameInput::default());
        assert!(
            g.chat
                .comments()
                .iter()
                .any(|c| crate::content::copy::CHAT_GLASS_BREAK.contains(&c.text)),
            "a glass break must reach the chat"
        );
    }

    #[test]
    fn ghost_pad_vanishes_after_bounce_budget() {
        for (character, budget) in [("mochi_tan", 1), ("shore_echo", 2)] {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::Ghost, false);
            g.platforms[0].bounces_left = g.tune.ghost_bounces;
            let mut bounces = 0;
            for _ in 0..400 {
                let ev = g.update(&GameInput::default());
                bounces += ev
                    .iter()
                    .filter(|e| **e == GameEvent::Sfx(Sfx::Jump))
                    .count();
            }
            assert_eq!(bounces, budget, "{character}");
        }
    }

    #[test]
    fn player_wraps_horizontally() {
        let mut g = with_char("mochi_tan");
        g.player.pos.x = -15.9;
        g.player.vel.x = -380.0;
        g.update(&GameInput {
            steer: -1.0,
            ..Default::default()
        });
        assert_eq!(g.player.pos.x, player::WRAP_MAX);
        g.player.pos.x = 495.9;
        g.player.vel.x = 380.0;
        g.update(&GameInput {
            steer: 1.0,
            ..Default::default()
        });
        assert_eq!(g.player.pos.x, player::WRAP_MIN);
        assert_eq!(g.player.ghost_offset(), Some(480.0));
    }

    #[test]
    fn steering_respects_max_speed_and_perk() {
        for (character, max) in [("mochi_tan", 380.0), ("gnomie_roo", 425.6)] {
            let mut g = with_char(character);
            for _ in 0..60 {
                g.update(&GameInput {
                    steer: 1.0,
                    ..Default::default()
                });
            }
            assert!(
                (g.player.vel.x - max).abs() < 0.5,
                "{character}: {}",
                g.player.vel.x
            );
        }
    }

    #[test]
    fn drag_deadzone_stops_steering() {
        let g = with_char("mochi_tan");
        let x = g.player.pos.x;
        assert_eq!(g.player.steer_input(0.0, Some(x + 10.0)), 0.0);
        assert_eq!(g.player.steer_input(0.0, Some(x + 30.0)), 0.5);
        assert_eq!(g.player.steer_input(0.0, Some(x - 200.0)), -1.0);
    }

    #[test]
    fn falling_below_camera_ends_run() {
        let mut g = with_char("mochi_tan");
        g.platforms.clear();
        g.cam_top = -2000.0;
        let mut died = false;
        for _ in 0..10 {
            died |= g.update(&GameInput::default()).contains(&GameEvent::Died);
        }
        assert!(died && g.is_over());
        assert!(g.update(&GameInput::default()).is_empty());
    }

    #[test]
    fn camera_only_moves_up_and_height_tracks_climb() {
        let mut g = with_char("mochi_tan");
        let input = GameInput::default();
        let mut last = g.cam_top;
        for _ in 0..600 {
            g.update(&input);
            assert!(g.cam_top <= last);
            last = g.cam_top;
        }
        assert!(g.height_m() >= 8);
        assert_eq!(g.stats().height_m, g.height_m());
    }

    #[test]
    fn perks_change_documented_numbers() {
        let t = |p| Tuning::for_perk(p);
        let base = t(Perk::ComfyVibes);
        assert_eq!(base.jump_vy, -730.0);
        assert_eq!(t(Perk::EchoResonance).jump_vy, -752.0);
        assert_eq!(t(Perk::EchoResonance).ghost_bounces, 2);
        assert_eq!(t(Perk::TrashcanDiver).superchat_bonus, 2);
        assert_eq!(base.superchat_bonus, 0);
        assert!(t(Perk::BlueEnvelopeDodge).start_shield);
        assert!(with_char("sensei_chan").player.shield);
        let db = t(Perk::DoubleBark);
        let ratio = (db.spring_vy / base.spring_vy).powi(2);
        assert!((ratio - 1.15).abs() < 1e-4);
        let zl = (db.zipline_vy / base.zipline_vy).powi(2);
        assert!((zl - 1.15).abs() < 1e-4);
        assert!((t(Perk::FlashFreezeDash).accel - 2990.0).abs() < 0.1);
        assert!((t(Perk::FinalSpurt).spurt_time - 3.25).abs() < 1e-4);
        assert!((t(Perk::FinalSpurt).halo_time - 2.0).abs() < 1e-4);
        assert!((t(Perk::BigStomp).stomp_vy - -916.788).abs() < 1e-2);
        assert_eq!(t(Perk::DeepPockets).shield_hits, 2);
        assert_eq!(base.shield_hits, 1);
    }

    #[test]
    fn big_stomp_bounces_higher() {
        let stomp = |character| {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::Normal, false);
            g.player.pos = Vec2::new(240.0, 400.0);
            g.player.vel = Vec2::new(0.0, 300.0);
            g.enemies.push(Enemy::new(
                EnemyKind::Slime,
                Vec2::new(240.0, 420.0),
                0.0,
                1.0,
            ));
            for _ in 0..30 {
                let ev = g.update(&GameInput::default());
                if ev.contains(&GameEvent::Sfx(Sfx::EnemyPop)) {
                    return -g.player.vel.y;
                }
            }
            panic!("no stomp");
        };
        let base = stomp("mochi_tan");
        assert!((base - 820.0).abs() < 1e-3, "{base}");
        let boosted = stomp("oni_giri");
        assert!((boosted / base - 1.25f32.sqrt()).abs() < 1e-3, "{boosted}");
    }

    /// Clear the world and drop the player into the empty lower screen (cam_top stays 0,
    /// and the generator only refills above `cam_top - GEN_AHEAD`, so nothing spawns
    /// in the fall band).
    fn empty_fall(g: &mut GameState, x: f32, y: f32, vy: f32) {
        g.platforms.clear();
        g.pickups.clear();
        g.enemies.clear();
        g.player.pos = Vec2::new(x, y);
        g.player.vel = Vec2::new(0.0, vy);
    }

    #[test]
    fn doomed_when_no_rescue_below() {
        let mut g = with_char("mochi_tan");
        empty_fall(&mut g, 240.0, 700.0, 100.0);
        assert!(!g.doomed());
        g.update(&GameInput::default());
        assert!(g.doomed(), "falling with nothing below is doomed");
        assert!(g.doomed_alpha() > 0.0 && g.doomed_alpha() <= DOOMED_ALPHA);
        // The darkening fades in toward its cap while the condition holds.
        for _ in 0..20 {
            g.update(&GameInput::default());
        }
        assert!((g.doomed_alpha() - DOOMED_ALPHA).abs() < 1e-6);
        // The flag latches once per run, but the veil lifts while a rescue is reachable.
        g.platforms.push(Platform::new(
            PlatformKind::Normal,
            240.0,
            g.player.pos.y + 20.0,
        ));
        let a = g.doomed_alpha();
        g.update(&GameInput::default());
        assert!(g.doomed(), "doomed latches once per run");
        assert!(g.doomed_alpha() < a, "the darkening fades back out");
    }

    #[test]
    fn pad_below_the_fall_line_still_counts_as_rescue() {
        let mut g = with_char("mochi_tan");
        // Feet at 820: the fall line is 830, but the run only ends once the top (feet -
        // HITBOX_H) passes it, so a pad at 850 is still landable.
        empty_fall(&mut g, 240.0, 820.0, 100.0);
        g.platforms
            .push(Platform::new(PlatformKind::Normal, 240.0, 850.0));
        g.update(&GameInput::default());
        assert!(!g.doomed(), "a pad below the fall line is still a rescue");
        assert_eq!(g.doomed_alpha(), 0.0);
    }

    #[test]
    fn not_doomed_while_a_pad_is_reachable() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.player.pos = Vec2::new(240.0, 600.0);
        g.player.vel = Vec2::new(0.0, 100.0);
        g.update(&GameInput::default());
        assert!(!g.doomed(), "a pad directly below is a reachable rescue");
        assert_eq!(g.doomed_alpha(), 0.0);
    }

    #[test]
    fn doomed_when_the_only_pad_is_out_of_reach() {
        let mut g = with_char("mochi_tan");
        empty_fall(&mut g, 464.0, 700.0, TERMINAL_VY);
        // Falling at terminal speed with little fall line left: the center pad is the
        // furthest from the right edge even accounting for the screen wrap, and there is
        // almost no time left to steer across.
        g.platforms
            .push(Platform::new(PlatformKind::Normal, 240.0, 780.0));
        g.update(&GameInput::default());
        assert!(g.doomed(), "the far pad cannot be reached in the time left");
    }

    #[test]
    fn safe_mode_means_not_doomed_until_used() {
        let mut g = with_char("beep_ko");
        empty_fall(&mut g, 240.0, 700.0, 500.0);
        g.update(&GameInput::default());
        assert!(!g.doomed(), "an unused Safe Mode can still save the run");
        // First fall past the line: Safe Mode relaunches instead of dooming.
        g.player.pos = Vec2::new(240.0, FALL_LINE + HITBOX_H - 2.0);
        g.player.vel = Vec2::new(0.0, 100.0);
        for _ in 0..2 {
            g.update(&GameInput::default());
        }
        assert!(!g.is_over());
        assert!(!g.doomed());
        // Second fall with Safe Mode spent: doomed fires before the actual fall.
        g.player.pos = Vec2::new(240.0, FALL_LINE + HITBOX_H + 50.0);
        g.player.vel = Vec2::new(0.0, TERMINAL_VY);
        g.update(&GameInput::default());
        assert!(g.doomed());
        assert!(g.is_over());
    }

    #[test]
    fn safe_mode_relaunches_once_then_dies() {
        let mut g = with_char("beep_ko");
        g.platforms.clear();
        g.cam_top = -2000.0;
        g.player.pos = Vec2::new(240.0, g.cam_top + FALL_LINE + HITBOX_H - 2.0);
        g.player.vel = Vec2::new(0.0, 100.0);
        let mut ev = Vec::new();
        for _ in 0..2 {
            ev.extend(g.update(&GameInput::default()));
        }
        assert!(ev.contains(&GameEvent::Sfx(Sfx::Spring)), "{ev:?}");
        assert!(!ev.contains(&GameEvent::Died));
        assert!(!g.is_over(), "the first fall must not end the run");
        assert_eq!(g.player.vel.y, g.tune.spring_vy);
        assert!(g.player.invuln > 0.0);

        // The second fall ends the run normally.
        g.platforms.clear();
        g.player.pos = Vec2::new(240.0, g.cam_top + FALL_LINE + HITBOX_H + 50.0);
        g.player.vel = Vec2::new(0.0, 950.0);
        let mut died = false;
        for _ in 0..10 {
            died |= g.update(&GameInput::default()).contains(&GameEvent::Died);
        }
        assert!(died && g.is_over());
    }

    #[test]
    fn glass_break_pays_nothing_superchats_are_the_only_money() {
        for character in ["mochi_tan", "shroomi"] {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::Breakable, false);
            let before = g.stats().superchat_money;
            let mut ev = Vec::new();
            for _ in 0..30 {
                ev.extend(g.update(&GameInput::default()));
            }
            assert!(ev.contains(&GameEvent::Sfx(Sfx::BreakPad)), "{character}");
            // The break itself pays nothing: every coin must come from a superchat spawn.
            let money_events = ev
                .iter()
                .filter(|e| matches!(e, GameEvent::MoneyGained(_)))
                .count();
            let superchat_sfx = ev
                .iter()
                .filter(|e| matches!(e, GameEvent::Sfx(Sfx::Superchat)))
                .count();
            assert_eq!(
                money_events, superchat_sfx,
                "{character}: money without superchat"
            );
            let gained: u32 = ev
                .iter()
                .filter_map(|e| match e {
                    GameEvent::MoneyGained(n) => Some(*n),
                    _ => None,
                })
                .sum();
            assert_eq!(g.stats().superchat_money - before, gained, "{character}");
        }
    }

    #[test]
    fn glass_charm_soft_bounces_before_shattering() {
        let mut g = with_char("hazel_hex");
        single_pad(&mut g, PlatformKind::Breakable, false);
        for _ in 0..60 {
            g.update(&GameInput::default());
            if g.player.vel.y < 0.0 {
                break;
            }
        }
        assert!(
            (g.player.vel.y - (-560.0)).abs() < 1e-3,
            "{}",
            g.player.vel.y
        );
        assert!(g.platforms[0].shatter.is_some());
        let mut plain = with_char("mochi_tan");
        single_pad(&mut plain, PlatformKind::Breakable, false);
        for _ in 0..60 {
            plain.update(&GameInput::default());
        }
        assert!(plain.player.vel.y > 0.0);
    }

    #[test]
    fn binky_counts_sketch_pad_streaks() {
        let mut g = with_char("momo_lop");
        single_pad(&mut g, PlatformKind::Normal, false);
        let mut flips = 0;
        let mut was_flipping = false;
        for _ in 0..1200 {
            g.update(&GameInput::default());
            let flipping = g.player.flip > 0.0;
            if flipping && !was_flipping {
                flips += 1;
            }
            was_flipping = flipping;
        }
        assert!(flips >= 2, "expected a flip every 5th bounce, saw {flips}");
        let mut other = with_char("mochi_tan");
        single_pad(&mut other, PlatformKind::Normal, false);
        for _ in 0..400 {
            other.update(&GameInput::default());
            assert!(other.player.flip == 0.0);
        }
    }

    #[test]
    fn regenerate_restores_the_shield_once_after_20s() {
        let mut g = with_char("lotl_lulu");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.player.shield = true;
        g.shield_hits = 1;
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        g.enemies.push(Enemy::new(
            EnemyKind::Lag,
            Vec2::new(240.0, 420.0),
            0.0,
            1.0,
        ));
        let mut ev = Vec::new();
        for _ in 0..10 {
            ev.extend(g.update(&GameInput::default()));
        }
        assert!(ev.contains(&GameEvent::Sfx(Sfx::ShieldBreak)));
        assert!(!g.player.shield);
        g.enemies.clear();
        g.platforms.clear();
        g.player.pos = Vec2::new(240.0, 0.0);
        for _ in 0..(REGEN_SECS / DT) as u32 + 10 {
            if g.is_over() {
                g.over = false;
                g.player.pos = Vec2::new(240.0, g.cam_top + 200.0);
                g.player.tumble = None;
            }
            g.update(&GameInput::default());
        }
        assert!(g.player.shield);
        // A second break does not come back.
        g.player.shield = false;
        g.shield_broken_t = None;
        g.update(&GameInput::default());
        assert!(!g.player.shield);
    }

    #[test]
    fn deep_pockets_absorbs_two_hits_and_cracks() {
        let mut g = with_char("kuji_ra");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.player.shield = true;
        g.shield_hits = 2;
        g.enemies.push(Enemy::new(
            EnemyKind::Slime,
            Vec2::new(240.0, 420.0),
            0.0,
            1.0,
        ));
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        for _ in 0..10 {
            g.update(&GameInput::default());
        }
        assert!(g.player.shield, "first hit must crack, not break");
        assert_eq!(g.shield_hits, 1);
        g.enemies.clear();
        g.enemies.push(Enemy::new(
            EnemyKind::Slime,
            Vec2::new(240.0, 420.0),
            0.0,
            1.0,
        ));
        g.player.invuln = 0.0;
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        for _ in 0..10 {
            g.update(&GameInput::default());
        }
        assert!(!g.player.shield, "second hit breaks it");
    }

    #[test]
    fn costume_party_confetti_only_for_pump_kin() {
        let count = |character| {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::Normal, false);
            g.player.pos = Vec2::new(240.0, 400.0);
            g.player.vel = Vec2::new(0.0, 300.0);
            g.enemies.push(Enemy::new(
                EnemyKind::Slime,
                Vec2::new(240.0, 420.0),
                0.0,
                1.0,
            ));
            for _ in 0..10 {
                g.update(&GameInput::default());
            }
            g.particles
                .items
                .iter()
                .filter(|p| p.shape == Shape::Confetti)
                .count()
        };
        assert!(count("pump_kin") >= 4);
        assert_eq!(count("mochi_tan"), 0);
    }

    #[test]
    fn generator_spawns_only_power_up_pickups() {
        let mut generator = Generator::new(77, 1);
        let (mut platforms, mut pickups, mut enemies) = (Vec::new(), Vec::new(), Vec::new());
        let mut out = Spawns {
            platforms: &mut platforms,
            pickups: &mut pickups,
            enemies: &mut enemies,
        };
        generator.fill(FLOOR_Y - 6000.0, false, &mut out);
        assert!(!pickups.is_empty(), "power-ups still spawn");
        assert!(pickups.iter().all(|p| matches!(
            p.kind,
            PickupKind::Spurt | PickupKind::Halo | PickupKind::Shield
        )));
    }

    #[test]
    fn superchats_pay_out_money_and_play_the_sfx() {
        let mut g = with_char("racco"); // Trashcan Diver: +2 per superchat
        g.chat.set_viewers(25000);
        g.chat.superchat_surge(8);
        let mut ev = Vec::new();
        for _ in 0..600 {
            ev.extend(g.update(&GameInput::default()));
        }
        let gained = g.stats().superchat_money;
        assert!(gained > 0, "no superchat paid out");
        assert!(ev.contains(&GameEvent::Sfx(Sfx::Superchat)));
        // Racco's +2 bonus is included: every payout is amount + 2, amounts are >= 4.
        assert!(gained >= 6);
        assert_eq!(g.money(), gained);
        // Every paid superchat is counted, and the top one tracked.
        let s = g.stats();
        assert!(s.superchats >= 1);
        assert!(s.top_superchat >= 6);
        assert!(s.top_superchat <= s.superchat_money);
        assert!(s.chat_messages >= s.superchats);
    }

    #[test]
    fn superchat_payout_pins_the_hype_banner() {
        let mut g = with_char("mochi_tan");
        g.chat.superchat_surge(3);
        let mut pinned = None;
        for _ in 0..600 {
            g.update(&GameInput::default());
            if pinned.is_none() {
                pinned = g.hype();
            } else if g.hype().is_some_and(|h| h.level > pinned.unwrap().level) {
                pinned = g.hype(); // keep the latest: the surge keeps the train growing
            }
        }
        let h = pinned.expect("a paid superchat pins the banner");
        assert!(h.amount >= 4, "banner shows the payout amount");
        assert!(h.level >= 2, "surge superchats build the hype train");
        assert!(h.t_left > 0.0 && h.t_left <= HYPE_WINDOW_S);
    }

    #[test]
    fn hype_banner_train_caps_and_expires_after_the_window() {
        let mut g = with_char("mochi_tan");
        g.note_superchat(12);
        let h = g.hype().unwrap();
        assert_eq!((h.amount, h.level), (12, 1));
        assert!((h.t_left - HYPE_WINDOW_S).abs() < 1e-6);
        // A new superchat refreshes the timer, shows the latest amount, grows the train.
        g.note_superchat(30);
        let h = g.hype().unwrap();
        assert_eq!((h.amount, h.level), (30, 2));
        assert!((h.t_left - HYPE_WINDOW_S).abs() < 1e-6);
        for _ in 0..20 {
            g.note_superchat(5);
        }
        assert_eq!(g.hype().unwrap().level, HYPE_MAX, "train level is capped");
        // The update loop ticks the timer; with no new superchats the banner unpins.
        for _ in 0..((HYPE_WINDOW_S / DT) as usize + 2) {
            g.update(&GameInput::default());
        }
        assert!(g.hype().is_none(), "banner unpins once the window lapses");
    }

    #[test]
    fn stomp_pops_slime_and_shield_absorbs_hit() {
        let mut g = with_char("pebbo");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.player.pos = Vec2::new(240.0, 400.0);
        g.player.vel = Vec2::new(0.0, 300.0);
        g.enemies.push(Enemy::new(
            EnemyKind::Slime,
            Vec2::new(240.0, 420.0),
            0.0,
            1.0,
        ));
        let mut ev = Vec::new();
        for _ in 0..10 {
            ev.extend(g.update(&GameInput::default()));
        }
        assert!(ev.contains(&GameEvent::Sfx(Sfx::EnemyPop)));
        // Enemy pops pay nothing anymore; superchats are the only money source.
        assert_eq!(g.money(), 0);
        assert_eq!(g.stats().enemies_defeated, 1);
        assert_eq!(g.stats().enemies_stomped, 1);

        let mut g = with_char("sensei_chan");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        g.enemies.push(Enemy::new(
            EnemyKind::Lag,
            Vec2::new(240.0, 420.0),
            0.0,
            1.0,
        ));
        let mut ev = Vec::new();
        for _ in 0..10 {
            ev.extend(g.update(&GameInput::default()));
        }
        assert!(ev.contains(&GameEvent::Sfx(Sfx::ShieldBreak)));
        assert!(!g.player.shield && g.player.tumble.is_none());
        assert_eq!(
            g.stats().enemies_stomped,
            0,
            "a shield break is not a stomp"
        );
    }

    #[test]
    fn shield_break_fires_shield_lost_chat() {
        let mut g = with_char("sensei_chan");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.set_chat(ChatMemory::default());
        // Run at max activity so chat events always fire (chance = 1.0).
        g.max_climb = 50000.0;
        // sensei_chan starts with a shield equipped at t=0; advance past 10 s so
        // the break is NOT a quick loss.
        for _ in 0..((11.0 / DT) as usize) {
            g.update(&GameInput::default());
        }
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        g.enemies.push(Enemy::new(
            EnemyKind::Lag,
            Vec2::new(240.0, 420.0),
            0.0,
            1.0,
        ));
        for _ in 0..10 {
            g.update(&GameInput::default());
        }
        assert!(!g.player.shield);
        let mem = g.chat.take_memory();
        assert!(
            !mem.recent(crate::game::danmaku::Pool::ShieldLost)
                .is_empty(),
            "Shield Lost pool was used"
        );
    }

    #[test]
    fn shield_break_within_10s_fires_quick_loss_chat() {
        // The chat event is chance-rolled; run several seeds to get a deterministic pass.
        let mut fired = 0;
        for seed in 1..20u64 {
            let mut g = GameState::new(
                Loadout {
                    character: "sensei_chan",
                    ..LOADOUT
                },
                seed,
            );
            single_pad(&mut g, PlatformKind::Normal, false);
            g.set_chat(ChatMemory::default());
            g.max_climb = 50000.0;
            g.player.pos = Vec2::new(240.0, 450.0);
            g.player.vel = Vec2::new(0.0, -300.0);
            g.enemies.push(Enemy::new(
                EnemyKind::Lag,
                Vec2::new(240.0, 420.0),
                0.0,
                1.0,
            ));
            for _ in 0..10 {
                g.update(&GameInput::default());
            }
            if !g.player.shield {
                let mem = g.chat.take_memory();
                if !mem
                    .recent(crate::game::danmaku::Pool::ShieldQuickLoss)
                    .is_empty()
                {
                    fired += 1;
                }
            }
        }
        assert!(fired > 0, "Shield Quick Loss fired in {fired}/19 seeds");
    }

    #[test]
    fn unshielded_hit_tumbles_then_dies() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        g.enemies.push(Enemy::new(
            EnemyKind::Lag,
            Vec2::new(240.0, 420.0),
            0.0,
            1.0,
        ));
        g.update(&GameInput::default());
        assert!(g.player.tumble.is_some() && !g.is_over());
        let mut died = false;
        for _ in 0..300 {
            died |= g.update(&GameInput::default()).contains(&GameEvent::Died);
        }
        assert!(died && g.is_over());
    }

    #[test]
    fn spurt_flies_and_chat_fires_once() {
        let mut g = with_char("gold_sprint");
        g.set_chat(ChatMemory::default());
        g.player.power = Some(Power {
            kind: Flight::Spurt,
            left: g.tune.spurt_time,
            total: g.tune.spurt_time,
        });
        let mut steps: usize = 0;
        let mut seen = 0;
        while g.player.power.is_some() {
            g.pickups.clear();
            g.update(&GameInput::default());
            seen = seen.max(g.chat.comments().len());
            steps += 1;
        }
        assert!(
            steps.abs_diff((3.25_f32 / DT).round() as usize) <= 1,
            "{steps}"
        );
        assert_eq!(g.player.vel.y, player::POWER_EXIT_VY);
        assert!(g.height_m() >= 300, "{}", g.height_m());
        let memory = g.take_chat_memory();
        let used = memory.recent(danmaku::Pool::M250).len();
        // Quiet stream: the 250 m milestone is a 35% roll for one line.
        assert!(used <= 1, "{used} 250m lines");
        assert!(seen <= 2, "{seen} comments while climbing to 300 m");
    }

    #[test]
    fn no_new_enemies_spawn_while_boost_active() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.player.power = Some(Power {
            kind: Flight::Spurt,
            left: 30.0,
            total: 30.0,
        });
        // Climb far enough that several enemy bands would normally roll.
        while g.player.power.is_some() && g.height_m() < 1500 {
            g.pickups.clear();
            g.update(&GameInput::default());
        }
        assert!(
            g.enemies.is_empty(),
            "enemies spawned during boost: {}",
            g.enemies.len()
        );
        assert!(
            g.height_m() >= 1500,
            "boost ended early at {} m",
            g.height_m()
        );
    }

    #[test]
    fn death_context_flags_and_cause() {
        let mut g = with_char("mochi_tan");
        g.shot_height(420);
        g.set_best_m(100);
        let ctx = g.context();
        assert!(ctx.pb && !ctx.short && !ctx.high && ctx.cause == DeathCause::Fell);
        assert!(g.death_context().is_none(), "computed at game over only");
        g.end_chat();
        assert_eq!(g.death_context(), Some(ctx));

        let mut short = with_char("mochi_tan");
        short.shot_height(80);
        assert!(short.context().short && !short.context().pb);

        let mut high = with_char("mochi_tan");
        high.shot_height(3000);
        assert!(high.context().high && !high.context().pb);
        let pb_high = {
            let mut g = with_char("mochi_tan");
            g.shot_height(3000);
            g.set_best_m(1000);
            g.context()
        };
        assert!(pb_high.pb && !pb_high.high, "PB wins over High");
    }

    #[test]
    fn glass_cause_needs_a_decoy_touch_within_three_seconds() {
        let mut g = with_char("mochi_tan");
        g.shot_height(400);
        g.last_touch = Some((PlatformKind::Breakable, g.time));
        assert_eq!(g.context().cause, DeathCause::Glass);
        g.last_touch = Some((PlatformKind::Breakable, g.time - 3.1));
        assert_eq!(g.context().cause, DeathCause::Fell);
        g.last_touch = Some((PlatformKind::Normal, g.time));
        assert_eq!(
            g.context().cause,
            DeathCause::Fell,
            "solid pad is not Glass"
        );
    }

    #[test]
    fn enemy_death_cause_wins_over_fell() {
        let mut g = with_char("mochi_tan");
        g.shot_height(400);
        g.enemy_death = true;
        assert_eq!(g.context().cause, DeathCause::Enemy);
    }

    #[test]
    fn danmaku_keeps_going_after_game_over() {
        let mut g = with_char("mochi_tan");
        g.set_chat(ChatMemory::default());
        g.shot_height(600);
        g.end_chat();
        g.over = true;
        let mut seen = 0;
        for _ in 0..60 * 40 {
            g.chat_update_after_death(DT);
            seen = seen.max(g.chat.comments().len());
            assert!(g.chat.comments().len() <= danmaku::MAX_ACTIVE);
        }
        assert!(seen >= 1, "after-death chat never appears");
        g.clear_chat();
        assert!(g.chat.comments().is_empty());
    }

    #[test]
    fn fresh_pad_streak_counts_then_resets_on_a_used_pad() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        let mut streak_after_bounce = Vec::new();
        for _ in 0..1200 {
            let ev = g.update(&GameInput::default());
            if ev.contains(&GameEvent::Sfx(Sfx::Jump)) {
                streak_after_bounce.push(g.fresh_streak);
            }
        }
        assert!(streak_after_bounce.len() >= 3, "{:?}", streak_after_bounce);
        assert_eq!(streak_after_bounce[0], 1, "first landing on a fresh pad");
        assert!(
            streak_after_bounce[1..].iter().all(|&s| s == 0),
            "re-landing on the used pad resets: {streak_after_bounce:?}"
        );
    }

    #[test]
    fn fresh_pad_streak_caps_at_combo_max() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        let bounce_once = |g: &mut GameState| {
            for _ in 0..240 {
                let ev = g.update(&GameInput::default());
                if ev.contains(&GameEvent::Sfx(Sfx::Jump)) {
                    return;
                }
            }
            panic!("no bounce");
        };
        g.fresh_streak = COMBO_MAX - 1;
        bounce_once(&mut g);
        assert_eq!(g.fresh_streak, COMBO_MAX, "capped, not COMBO_MAX + 1");
        assert!(g.platforms[0].used);
        for _ in 0..5 {
            bounce_once(&mut g);
            assert_eq!(
                g.fresh_streak, COMBO_MAX,
                "rainbow combo cracks on a used pad instead of resetting"
            );
        }
        bounce_once(&mut g);
        assert_eq!(
            g.fresh_streak, 0,
            "sixth consecutive reuse at the cap resets"
        );
        g.platforms[0].used = false;
        g.fresh_streak = COMBO_MAX;
        bounce_once(&mut g);
        assert_eq!(g.fresh_streak, COMBO_MAX);
    }

    #[test]
    fn used_pad_cracks_by_combo_tier_before_resetting() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);

        // Muted tier (<= 20): a used pad resets immediately.
        g.fresh_streak = 20;
        g.combo_cracks = 0;
        g.platforms[0].used = true;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 0, "muted combo resets on a used pad");

        // Pink tier (21..50): one crack, reset on the second consecutive reuse.
        g.fresh_streak = 21;
        g.combo_cracks = 0;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 21, "pink: first reuse cracks, streak holds");
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 0, "pink: second consecutive reuse resets");

        // Yellow tier (51..99): three cracks, reset on the fourth.
        g.fresh_streak = 51;
        g.combo_cracks = 0;
        for _ in 0..3 {
            g.count_fresh_landing(0);
            assert_eq!(g.fresh_streak, 51, "yellow: cracks hold the streak");
        }
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 0, "yellow: fourth consecutive reuse resets");

        // Rainbow (100): five cracks, reset on the sixth.
        g.fresh_streak = COMBO_MAX;
        g.combo_cracks = 0;
        for _ in 0..5 {
            g.count_fresh_landing(0);
            assert_eq!(g.fresh_streak, COMBO_MAX, "rainbow: cracks hold the cap");
        }
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 0, "rainbow: sixth consecutive reuse resets");
    }

    #[test]
    fn fresh_pad_landing_clears_combo_cracks() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.fresh_streak = 30; // pink
        g.platforms[0].used = true;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 30, "cracked once");
        g.platforms[0].used = false;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 31, "fresh pad extends the streak");
        g.count_fresh_landing(0);
        assert_eq!(
            g.fresh_streak, 31,
            "crack count was cleared by the fresh pad"
        );
        g.count_fresh_landing(0);
        assert_eq!(
            g.fresh_streak, 0,
            "second consecutive reuse after a fresh pad resets"
        );
    }

    #[test]
    fn combo_67_triggers_a_six_seveeeen_surge() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        g.fresh_streak = COMBO_SIX_SEVEN - 1;
        let mut max_six_seven = 0;
        let mut first_bounce_streak = None;
        for _ in 0..600 {
            let ev = g.update(&GameInput::default());
            if first_bounce_streak.is_none() && ev.contains(&GameEvent::Sfx(Sfx::Jump)) {
                first_bounce_streak = Some(g.fresh_streak);
            }
            let on_screen = g
                .chat
                .comments()
                .iter()
                .filter(|c| c.text == "SIX SEVEEEEN")
                .count();
            max_six_seven = max_six_seven.max(on_screen);
        }
        assert_eq!(
            first_bounce_streak,
            Some(COMBO_SIX_SEVEN),
            "first landing on the fresh pad at 66 -> 67"
        );
        assert!(
            max_six_seven >= 2,
            "combo 67 should surge multiple SIX SEVEEEEN at once, max on screen: {max_six_seven}"
        );
    }

    #[test]
    fn bunny_after_used_pad_counts_as_combo_two() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, false);
        for _ in 0..240 {
            let ev = g.update(&GameInput::default());
            if ev.contains(&GameEvent::Sfx(Sfx::Jump)) {
                break;
            }
        }
        assert_eq!(g.fresh_streak, 1, "first landing on a fresh pad");
        assert!(g.platforms[0].used);
        g.platforms[0].spring = Some(platforms::Spring {
            offset: 0.0,
            anim: 1.0,
        });
        for _ in 0..240 {
            let ev = g.update(&GameInput::default());
            if ev.contains(&GameEvent::Sfx(Sfx::Spring)) {
                break;
            }
        }
        assert_eq!(g.stats().springs_hit, 1, "expected a bunny bounce");
        assert_eq!(
            g.fresh_streak, 2,
            "pad then its bunny counts as 2 combo, not a reset to 0"
        );
    }

    #[test]
    fn bunny_spring_bounce_extends_streak_instead_of_resetting() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Normal, true);
        g.fresh_streak = 5;
        for _ in 0..240 {
            let ev = g.update(&GameInput::default());
            if ev.contains(&GameEvent::Sfx(Sfx::Spring)) {
                break;
            }
        }
        assert_eq!(g.stats().springs_hit, 1, "expected a bunny bounce");
        assert_eq!(
            g.fresh_streak, 6,
            "bouncing on a bunny (spring pad) extends the combo, not resets it"
        );
    }

    #[test]
    fn thousands_format() {
        assert_eq!(hud::fmt_thousands(0), "0");
        assert_eq!(hud::fmt_thousands(1240), "1,240");
        assert_eq!(hud::fmt_thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn events_never_roll_below_1000m() {
        let mut g = with_char("mochi_tan");
        g.max_climb = 999.0 * 10.0;
        for _ in 0..500 {
            g.update_event(&mut Vec::new());
        }
        assert!(g.active_event().is_none(), "no event below 1,000 m");
    }

    #[test]
    fn event_rolls_above_1000m_but_rarely() {
        // Per-screen chance is small: over 20 screens (1,600 m) at seed 3 no event yet
        // is plausible, and the cooldown keeps them from stacking.
        let mut rolls = 0;
        for seed in 0..64u64 {
            let mut g = GameState::new(
                Loadout {
                    character: "mochi_tan",
                    ..LOADOUT
                },
                seed,
            );
            g.max_climb = 1000.0 * 10.0;
            for _ in 0..20 {
                g.max_climb += 800.0; // climb one screen (80 m) per roll
                g.update_event(&mut Vec::new());
            }
            if g.active_event().is_some() {
                rolls += 1;
            }
        }
        assert!(
            rolls <= 8,
            "events must not occur often: {rolls}/64 runs over 20 screens"
        );
    }

    #[test]
    fn event_starts_above_1000m_and_completion_surges_superchats() {
        let mut g = with_char("mochi_tan");
        let mut started = None;
        for _ in 0..6000 {
            g.max_climb += 10.0; // climb 1 m per step
            let mut ev = Vec::new();
            g.update_event(&mut ev);
            if let Some((kind, progress)) = g.active_event() {
                assert!((0.0..=1.0).contains(&progress));
                started = Some((kind, g.height_m()));
                break;
            }
        }
        let (kind, start_m) = started.expect("an event must roll eventually above 1,000 m");
        assert!(start_m >= 1000);
        // The generator is themed while the event runs.
        let duration_m = g.event.unwrap().duration_m;
        assert!((2 * events::SCREEN_M..=5 * events::SCREEN_M).contains(&duration_m));
        // Finish it: the surge of superchats pays out through the chat.
        g.max_climb = (start_m + duration_m) as f32 * 10.0 + 1.0;
        let mut ev = Vec::new();
        g.update_event(&mut ev);
        assert!(g.active_event().is_none(), "event completed");
        assert!(ev.contains(&GameEvent::Sfx(Sfx::Superchat)));
        assert_eq!(
            g.event_cooldown_until_m,
            g.height_m() + events::EVENT_COOLDOWN_M
        );
        let mut spawns = 0;
        for _ in 0..600 {
            g.max_climb += 10.0; // the run keeps climbing through the surge
            g.chat.clear_comments(); // keep lanes free so every surge line spawns
            g.chat.update(DT, g.height_m(), 0);
            spawns += g.chat.take_superchat_spawns().len();
        }
        assert!(
            spawns >= events::EVENT_SURGE_LINES,
            "completion surge should pay {} superchats, got {spawns} (event {kind:?})",
            events::EVENT_SURGE_LINES,
        );
    }

    #[test]
    fn money_rush_ticks_forced_superchats_while_active() {
        let mut g = with_char("mochi_tan");
        g.event = Some(events::ActiveEvent {
            kind: events::EventKind::MoneyRush,
            start_m: 1000,
            duration_m: 400,
        });
        g.max_climb = 1100.0 * 10.0;
        for _ in 0..120 {
            g.update_event(&mut Vec::new()); // 2 s of ticks at MONEY_RUSH_TICK_S
        }
        let mut spawns = 0;
        for _ in 0..600 {
            g.max_climb += 10.0; // the run keeps climbing while the rush is active
            g.chat.update(DT, g.height_m(), 0);
            spawns += g.chat.take_superchat_spawns().len();
        }
        assert!(
            spawns >= 4,
            "money rush should stream superchats, got {spawns}"
        );
    }

    #[test]
    fn glass_gauntlet_pad_bounces_once_then_shatters() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Breakable, false);
        g.platforms[0].bounce_then_break = true;
        g.platforms[0].guaranteed = true;
        let mut bounced = false;
        for _ in 0..30 {
            let ev = g.update(&GameInput::default());
            if ev.contains(&GameEvent::Sfx(Sfx::Jump)) {
                bounced = true;
                break;
            }
        }
        assert!(bounced, "gauntlet glass must bounce");
        assert_eq!(g.player.vel.y, -730.0);
        assert!(g.platforms[0].shatter.is_some(), "and then shatter");
    }
}
