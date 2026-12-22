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
pub mod ruler;
pub mod sprites;
pub mod stages;

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use crate::audio::Jingle;
use crate::audio::sfx::{self, Sfx};
use crate::economy::RunStats;
use crate::render::palette::{self as pal, rgb};
use crate::render::{self, Fonts};
use crate::rng::Rng;
use danmaku::{ChatEvent, ChatMemory, Danmaku, Pool};
use entities::{Enemy, EnemyKind, PowerUp, PowerUpKind, SHIELD_INVULN};
use events::{
    ActiveEvent, DebugEvent, EVENT_COOLDOWN_M, EVENT_MIN_M, EVENT_ROLL_CHANCE, EVENT_SURGE_LINES,
    EventKind, MONEY_RUSH_PER_TICK, MONEY_RUSH_TICK_S, SCREEN_M,
};
use particles::{Particles, Shape};
use platforms::{FLOOR_Y, Generator, Platform, PlatformKind, SPRING_H, SPRING_HALF_W, Spawns};
use player::{
    DT, FLIP_TIME, Flight, GRAVITY, HITBOX_H, HITBOX_W, Player, Power, TERMINAL_VY, Tuning,
};
use stages::Stage;

/// Camera keeps the player top this far below the screen top (upward-only tracking).
/// World pixels per displayed meter.
pub const PX_PER_M: f32 = 10.0;
pub const CAMERA_LEAD: f32 = 340.0 + render::EXTRA_H;
/// Extra lead while a jetpack flight (Last Spurt, Student Halo) runs: the camera runs ahead of the player (player sits
/// lower on screen) so oncoming enemies are visible before the flight ends.
const JETPACK_CAMERA_EXTRA: f32 = 220.0;
const JETPACK_CAMERA_RISE_SPEED: f32 = 500.0;
const JETPACK_CAMERA_SETTLE_SPEED: f32 = 120.0;
/// Run ends when the player top drops below `camera_top + FALL_LINE`.
pub const FALL_LINE: f32 = 830.0 + render::EXTRA_H;
/// Stage transitions: the safe pad lands this far under the frozen player, and nothing
/// may sit within `SAFE_PAD_HEADROOM` above it.
const SAFE_PAD_DROP: f32 = 70.0;
const SAFE_PAD_HEADROOM: f32 = 230.0;
/// Fall death (owner request, after the classic platformer pit death): a beat with the
/// player out of sight, then a hop up from below the screen with flailing limbs.
const DEATH_FALL_PAUSE_S: f32 = 0.35;
const DEATH_POP_VY: f32 = -1350.0;
/// Enemy death: frozen and gray for a beat, tipped over onto its side, then dropped.
const DEATH_FREEZE_S: f32 = 0.5;
const DEATH_TIP_S: f32 = 0.35;
/// The death animation ends once the player's top is this far below the screen.
const DEATH_OFFSCREEN: f32 = 860.0 + render::EXTRA_H;
pub const LANDING_SLACK: f32 = 4.0;
pub const CULL_BELOW: f32 = 900.0 + render::EXTRA_H;
pub const TOUCH_HINT_TIME: f32 = 3.0;
/// A pad caught this low on screen counts as a near-death save for chat.
const NEAR_DEATH_SCREEN_Y: f32 = 700.0 + render::EXTRA_H;
/// Fresh-pad combo starts showing mid-screen at this streak length (docs/chat-triggers.md).
pub const COMBO_MIN_SHOW: u32 = 5;
/// Fresh-pad combo of the rainbow tier. The combo keeps counting past it, but the tier
/// (color, retry hearts) and every chat effect stop growing here.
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
    } else if streak >= 50 {
        3
    } else if streak >= 20 {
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
/// Horizontal slack on a soft-lock hop, in px. `max_speed * airtime` is already an upper
/// bound; this matches the slack in `max_reach_dx` (which the generator uses to guarantee
/// its path), so a jump the generator calls reachable is never called unreachable here.
const SOFT_LOCK_X_SLACK: f32 = 20.0;
/// Stack capacity for the soft-lock BFS (Android: no per-step allocation). The live world
/// spans ~1,500 px of generation over the minimum 46 px gap, so a few dozen pads, their
/// springs and the enemy bands fit well under this.
const MAX_LANDABLES: usize = 256;
/// Spacing of an up/down mover's bounce-graph nodes along its sweep (px).
const LIFT_NODE_STEP: f32 = 50.0;
/// Doomed checks step the BFS once every this many fixed steps: surfaces barely move
/// between checks, and the per-step fall test still runs every frame.
const SOFT_LOCK_CHECK_STEPS: u32 = 6;
/// Seconds a soft-lock must hold before the camera starts rising, so the dim and the
/// `Doomed` chat land first.
const SOFT_LOCK_GRACE_S: f32 = 1.0;
/// Seconds the doomed verdict must hold without a break before the run counts as doomed
/// (dim, UNRECOVERABLE label, chat, soft-lock rise). Filters out the last instants of an
/// ordinary fall and brief misreads (owner decision).
pub const DOOMED_CONFIRM_S: f32 = 2.0;
/// Px/s the camera rises (cam_top drops) while a run is soft-locked. A looping player is
/// usually a few hundred px short of the fall line, so the grace plus the rise ends the
/// run about 4-7 s after the soft-lock starts.
const SOFT_LOCK_RISE_SPEED: f32 = 50.0;

/// Seconds a Superstar lasts (DESIGN §2.4); another shield refreshes it to full.
pub const SUPERSTAR_S: f32 = 10.0;
/// Seconds an Energy Drink boosts jumps: the Superstar launch, no invincibility.
pub const ENERGY_S: f32 = SUPERSTAR_S;
/// Share of the screen height, from the top, a ghost pad scrolls past before it fades.
const GHOST_WAKE_FROM: f32 = 1.0 / 3.0;
/// Spike landing hitbox trim on each side (px), so a toe on the edge survives.
const SPIKE_FORGIVE: f32 = 2.0;
/// Last seconds of a Superstar that flicker as a warning.
pub const SUPERSTAR_WARN_S: f32 = 2.0;
/// Superstar star-particle emission cadence.
const SUPERSTAR_FX_S: f32 = 0.1;

/// One node of the soft-lock bounce graph: a landable top, its horizontal span (a moving
/// surface covers its whole travel range) and the launch speed a bounce off it gets.
#[derive(Clone, Copy)]
struct Landable {
    top: f32,
    x_lo: f32,
    x_hi: f32,
    launch_vy: f32,
    /// On the guaranteed path (not an optional bunny chain pad or an enemy), so it can
    /// count as the frontier the climb must reach.
    on_path: bool,
}

impl Landable {
    const EMPTY: Landable = Landable {
        top: 0.0,
        x_lo: 0.0,
        x_hi: 0.0,
        launch_vy: 0.0,
        on_path: false,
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

/// Superchat chips pinned on the ticker at once; a seventh payout drops the oldest.
pub const HYPE_CHIP_MAX: usize = 6;
/// Hype-train level cap shown beside the superchat ticker.
pub const HYPE_TRAIN_MAX: u32 = 9;
/// Extra payout per hype-train level above the first (DESIGN §7.3.1): about +24% at 9.
pub const HYPE_GAIN_PER_LEVEL: f32 = 0.03;

/// Hype-train money multiplier at `level` (0..=[`HYPE_TRAIN_MAX`]): `1` below the train,
/// then `1 + 0.03 * (level - 1)`.
pub fn hype_gain_multiplier(level: u32) -> f32 {
    if level < 2 {
        return 1.0;
    }
    1.0 + HYPE_GAIN_PER_LEVEL * (level.min(HYPE_TRAIN_MAX) - 1) as f32
}

/// A paid amount after the hype-train multiplier, rounded to the nearest coin.
pub fn hype_payout(base: u32, level: u32) -> u32 {
    let scaled = (base as f32 * hype_gain_multiplier(level)).round() as u32;
    scaled.max(base)
}

/// Hype-train level where the RGB treatment starts; levels 0 and 1 stay clean.
pub const HYPE_RGB_FROM: u32 = 2;

/// Strength of the RGB hype effect at `level` (DESIGN §7.3.1): exactly `0` below level
/// 2, then a smooth ramp from a subtle `0.15` at 2 to a full `1.0` at the cap.
pub fn hype_rgb_intensity(level: u32) -> f32 {
    if level < HYPE_RGB_FROM {
        return 0.0;
    }
    let span = (HYPE_TRAIN_MAX - HYPE_RGB_FROM) as f32;
    let t = ((level.min(HYPE_TRAIN_MAX) - HYPE_RGB_FROM) as f32 / span).clamp(0.0, 1.0);
    0.15 + 0.85 * t
}

/// Lower amount bounds of ticker tiers 1..=6 (tier 0 starts at the smallest payout).
const SUPERCHAT_TIER_MIN: [u32; 6] = [8, 10, 12, 14, 16, 18];
/// Seconds a chip stays pinned per tier: `6.0 s` smallest up to `20.0 s` biggest.
const SUPERCHAT_TIER_S: [f32; 7] = [6.0, 8.5, 11.0, 13.5, 16.0, 18.0, 20.0];

/// Ticker tier (`0..=6`) for a superchat amount (DESIGN §7.3.1 colour ladder).
pub fn superchat_tier(amount: u32) -> usize {
    SUPERCHAT_TIER_MIN
        .iter()
        .filter(|&&lo| amount >= lo)
        .count()
}

/// Seconds the ticker chip for `amount` stays pinned (grows with the tier).
pub fn superchat_duration(amount: u32) -> f32 {
    SUPERCHAT_TIER_S[superchat_tier(amount)]
}
/// Combo hype added per fresh-pad combo step, up to the rainbow tier (DESIGN §2.2
/// "Combo hype").
pub const HYPE_PER_STEP: f32 = 0.005;
/// Hidden hype added when a jump that wrapped through a screen border lands on a pad
/// (DESIGN §2.2 "Combo hype"): four fresh-pad steps' worth.
pub const WRAP_JUMP_HYPE: f32 = 4.0 * HYPE_PER_STEP;
/// Combo hype cap: `x2` live viewers (DESIGN §2.2 "Combo hype").
pub const HYPE_MAX: f32 = 1.0;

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

/// Hidden combo hype multiplier at a fresh-pad `combo` (DESIGN §2.2 "Combo hype"):
/// live viewers scale by `1 + hype`.
pub fn combo_hype(combo: u32) -> f32 {
    (combo as f32 * HYPE_PER_STEP).min(HYPE_MAX)
}

/// Expected Live Viewers at `height_m` with a fresh-pad `combo`: the height target
/// times the combo hype, truncated like the HUD value. The enemy bonus (+15 per
/// enemy) and the smoothed wobble are left out; both average out over a run.
pub fn expected_viewers(height_m: u32, combo: u32) -> u32 {
    (viewer_target(height_m) * (1.0 + combo_hype(combo))).max(1.0) as u32
}

/// What ended the run (DESIGN §7.3.4); exactly one applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathCause {
    /// The last pad touched before the fall was a glass bait decoy that shattered.
    Glass,
    /// The run ended by an enemy hit (tumble-out).
    Enemy,
    /// The doomed state was active when the run ended (docs/chat-triggers.md
    /// "Doomed rules"): no rescue was left, so the run could no longer be saved.
    Doomed,
    Fell,
    /// Landed on a spike (Stage 2+).
    Spike,
}

impl DeathCause {
    pub fn pool(self) -> danmaku::Pool {
        match self {
            DeathCause::Glass => danmaku::Pool::CauseGlass,
            DeathCause::Enemy => danmaku::Pool::CauseEnemy,
            DeathCause::Doomed => danmaku::Pool::CauseDoomed,
            DeathCause::Fell => danmaku::Pool::CauseFell,
            DeathCause::Spike => danmaku::Pool::CauseSpike,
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
    /// The enemy that landed the killing hit; only set when `cause` is Enemy.
    pub killer: Option<EnemyKind>,
    /// The run's peak Live Viewers; sizes the death burst.
    pub peak_viewers: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loadout {
    pub character: &'static str,
    pub hat: &'static str,
    pub trail: &'static str,
    pub skin: &'static str,
    pub background: &'static str,
    /// Selected outfit (0 = default; 1/2 need levels 2/5).
    pub outfit: u8,
}

/// One chip on the pinned superchat ticker (DESIGN §7.3.1): the payout, how long it
/// stays pinned, the countdown left and when it slid in. The formatted label is cached
/// at creation so drawing never allocates.
#[derive(Clone, Debug, PartialEq)]
pub struct Hype {
    pub amount: u32,
    pub tier: usize,
    pub label: String,
    /// Seconds the chip stays pinned; fixed by the amount's tier.
    pub duration: f32,
    pub t_left: f32,
    /// Seconds since the chip was pinned (drives the slide-in).
    pub age: f32,
}

/// Coins thrown by a superchat donor, level flight to the ticker.
pub const COIN_CAP: usize = 32;
/// The money counter in the HUD bar, where the coins land.
pub const COIN_TARGET: Vec2 = Vec2::new(366.0, 22.0);
/// Base gravity of a thrown coin, px/s^2.
const COIN_GRAVITY: f32 = 1100.0;
/// Seconds a coin spends in the air before it reaches the target.
const COIN_FLIGHT_S: f32 = 0.62;
/// Seconds the coin lingers on the ticker while fading.
pub const COIN_FADE_S: f32 = 0.20;

/// Which side of the screen a coin is thrown from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoinSide {
    Left,
    Right,
}

/// One coin in flight toward the superchat chip (DESIGN §7.3.1 coin throw).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coin {
    pub start: Vec2,
    pub vel: Vec2,
    pub age: f32,
    pub flight: f32,
    pub size: f32,
    pub spin: f32,
    pub color: Color,
    pub side: CoinSide,
    /// Big-tier coins trail a sparkle as they fade.
    pub sparkle: bool,
    pub alive: bool,
}

impl Coin {
    const EMPTY: Coin = Coin {
        start: Vec2::ZERO,
        vel: Vec2::ZERO,
        age: 0.0,
        flight: 0.0,
        size: 0.0,
        spin: 0.0,
        color: pal::GOLD,
        side: CoinSide::Left,
        sparkle: false,
        alive: false,
    };

    /// Parabolic flight under gravity, pinned at the target once the flight is over.
    pub fn pos(&self) -> Vec2 {
        let t = self.age.min(self.flight);
        self.start + self.vel * t + Vec2::new(0.0, 0.5 * COIN_GRAVITY * t * t)
    }
}

/// Fixed-size coin pool (Android: no per-frame allocation). Past the cap the oldest
/// coin is recycled.
#[derive(Clone, Debug)]
pub struct Coins {
    items: [Coin; COIN_CAP],
    cursor: usize,
    live: usize,
}

impl Default for Coins {
    fn default() -> Self {
        Coins {
            items: [Coin::EMPTY; COIN_CAP],
            cursor: 0,
            live: 0,
        }
    }
}

impl Coins {
    pub fn len(&self) -> usize {
        self.live
    }

    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = &Coin> {
        self.items.iter().filter(|c| c.alive)
    }

    pub fn items_mut(&mut self) -> impl Iterator<Item = &mut Coin> {
        self.items.iter_mut().filter(|c| c.alive)
    }

    /// Add one coin, recycling the oldest slot once the pool is full.
    pub fn push(&mut self, coin: Coin) {
        let i = self.cursor;
        self.items[i] = Coin {
            alive: true,
            ..coin
        };
        self.cursor = (self.cursor + 1) % COIN_CAP;
        self.live = (self.live + 1).min(COIN_CAP);
    }

    pub fn clear(&mut self) {
        for c in &mut self.items {
            c.alive = false;
        }
        self.live = 0;
        self.cursor = 0;
    }

    pub fn update(&mut self) {
        let mut live = 0;
        for c in &mut self.items {
            if !c.alive {
                continue;
            }
            c.age += DT;
            c.spin += DT * 9.0;
            if c.age >= c.flight + COIN_FADE_S {
                c.alive = false;
            } else {
                live += 1;
            }
        }
        self.live = live;
    }
}

/// The show a payout buys (DESIGN §7.3.1): coin count, whether both sides throw, and
/// whether the coins sparkle. Tiers share the superchat SFX and ticker thresholds:
/// small below 10, medium 10..=15, big 16 and up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoinShow {
    pub coins: usize,
    pub both_sides: bool,
    pub sparkle: bool,
}

pub fn coin_show(amount: u32) -> CoinShow {
    if amount >= sfx::SUPERCHAT_BIG_FROM {
        CoinShow {
            coins: 14,
            both_sides: true,
            sparkle: true,
        }
    } else if amount >= sfx::SUPERCHAT_MEDIUM_FROM {
        CoinShow {
            coins: 8,
            both_sides: true,
            sparkle: false,
        }
    } else {
        CoinShow {
            coins: 4,
            both_sides: false,
            sparkle: false,
        }
    }
}

/// Launch one coin from `side` toward [`COIN_TARGET`], with the entrance angle and
/// speed jittered by `seed`.
fn launch_coin(side: CoinSide, seed: u32, sparkle: bool) -> Coin {
    let r = |k: u32| particles::hash01(seed, k);
    let start = match side {
        CoinSide::Left => Vec2::new(-14.0, 300.0 + r(1) * 260.0),
        CoinSide::Right => Vec2::new(494.0, 300.0 + r(2) * 260.0),
    };
    let flight = COIN_FLIGHT_S * (0.85 + r(3) * 0.3);
    // Solve the launch velocity so the parabola lands on the chip's left edge.
    let dx = COIN_TARGET.x - start.x;
    let vx = dx / flight;
    let vy = (COIN_TARGET.y - start.y - 0.5 * COIN_GRAVITY * flight * flight) / flight;
    let color = if sparkle {
        match seed % 3 {
            0 => pal::GOLD,
            1 => pal::GOLD_LIGHT,
            _ => pal::MINT,
        }
    } else {
        pal::GOLD
    };
    Coin {
        start,
        vel: Vec2::new(vx, vy),
        age: 0.0,
        flight,
        size: 13.0 + r(4) * 5.0,
        spin: r(5) * 6.0,
        color,
        side,
        sparkle,
        alive: true,
    }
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
    /// A superchat paid `amount` at `hype` train level; plays the tiered fanfare.
    SuperchatPaid {
        amount: u32,
        hype: u32,
    },
    Shake(f32, f32),
    /// The death animation started; the run ends (`Died`) when it finishes.
    DeathStarted,
    Died,
    /// A stage transition started: the music stops until `MusicResume`.
    MusicHold,
    /// Control is back after a stage transition: the music starts over.
    MusicResume,
}

/// Which death animation plays between the fatal moment and the result screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathAnim {
    /// Fell out of the screen: hop back up flailing, then drop away.
    Fall,
    /// Hit by an enemy: freeze gray, tip over, then drop away.
    Enemy,
}

/// The death animation in progress; the world stands still meanwhile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dying {
    pub anim: DeathAnim,
    /// Seconds since the fatal moment.
    pub t: f32,
    /// Run time at the fatal moment, so the animation does not count as play time.
    run_time: f32,
}

/// How the player looks during the death animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeathPose {
    pub rotation: f32,
    pub gray: bool,
    /// Seconds of arm and leg flailing, when flailing.
    pub flail: Option<f32>,
}

pub struct GameState {
    pub loadout: Loadout,
    pub tune: Tuning,
    pub player: Player,
    pub platforms: Vec<Platform>,
    pub power_ups: Vec<PowerUp>,
    pub enemies: Vec<Enemy>,
    pub particles: Particles,
    generator: Generator,
    rng: Rng,
    pub cam_top: f32,
    cam_extra: f32,
    pub time: f32,
    max_climb: f32,
    /// Height already checked for milestone confetti.
    ruler_m: u32,
    stats: RunStats,
    /// Landings in a row on pads not landed on before this run (fresh-pad streak).
    fresh_streak: u32,
    /// The combo has reset at least once this run, so `opening_combo` is final.
    combo_broken: bool,
    /// Bunny springs bounced in a row without landing on anything else.
    spring_chain: u32,
    wrap_chain: u32,
    /// Consecutive used-pad landings that cracked the combo instead of resetting it;
    /// cleared by a fresh-pad landing or a spring bounce.
    combo_cracks: u32,
    shield_hits: u8,
    /// When the current shield was equipped; used to detect a quick loss (< 10 s)
    /// for the Shield Quick Loss chat trigger.
    shield_equipped_t: Option<f32>,
    /// Seconds of Superstar left (DESIGN §2.4); 0 while inactive.
    pub superstar: f32,
    /// Seconds of Energy Drink left; 0 while inactive.
    pub energy: f32,
    best_m: u32,
    trail_t: f32,
    trail_n: u32,
    chat: Danmaku,
    hint_t: f32,
    steered: bool,
    over: bool,
    /// Last pad kind touched and when (DESIGN §7.3.4 Glass cause).
    /// The last pad touched was a glass decoy (it shattered instead of bouncing).
    baited: bool,
    /// Last pad the player bounced off and whether that bounce used it up (it vanished
    /// right after); feeds the Doomed chat's vanished-pad lines (docs/chat-triggers.md).
    last_bounce: Option<(PlatformKind, bool)>,
    enemy_death: bool,
    spike_death: bool,
    /// A pad already landed on was landed on again this run.
    reused: bool,
    /// The enemy that ended the run, for the game over cause line.
    killer: Option<EnemyKind>,
    death: Option<DeathContext>,
    dying: Option<Dying>,
    /// Current stage and the transition into it while it plays (`stages`).
    stage: Stage,
    shift: Option<stages::Shift>,
    /// How far above its spot the player is drawn, and its opacity (the run intro's
    /// entrance).
    entrance_offset: f32,
    entrance_alpha: f32,
    /// Displayed live-viewer count; rubber-bands around `viewer_target(height_m)`
    /// scaled by the combo hype multiplier.
    viewers_f: f32,
    /// Smoothed random wobble on top of the target.
    viewer_noise: f32,
    peak_viewers: u32,
    /// Special event (DESIGN §2.7) currently forcing the generator, if any.
    event: Option<ActiveEvent>,
    /// `--event <kind>` debug mode: force the 100 m event cycle instead of the rare
    /// per-screen roll (and never save while it is on).
    debug_event: Option<DebugEvent>,
    /// Events rolled this run, kept (even after completion) while their marker lines
    /// can be on screen, for the ruler's dashed start line and checkered finish line.
    event_marks: Vec<ActiveEvent>,
    /// Next height at which an event trigger roll happens (one per screen).
    event_roll_m: u32,
    /// No new event may start before this height (post-event quiet stretch).
    event_cooldown_until_m: u32,
    /// Money Rush event: time accumulator for the forced-superchat ticks.
    money_rush_t: f32,
    /// Next run time at which a random time-bound event (Money Rush, Stream Raid)
    /// may roll; they are not height-bound (see `events::MONEY_RUSH_*`).
    timed_event_next_t: f32,
    /// Pinned superchat ticker chips (DESIGN §7.3.1), newest first.
    hype_banner: Vec<Hype>,
    /// Hype-train level: consecutive superchats inside each other's windows.
    hype_train: u32,
    /// `HYPE xN` ticker tag, cached so drawing never formats.
    hype_tag: String,
    /// Biggest hype-train level reached this run (result-screen stat).
    max_hype_train: u32,
    /// Coins in flight from superchat donors (DESIGN §7.3.1), fixed-size pool.
    coins: Coins,
    /// RGB hype treatment enabled (off for screenshot captures and the banner).
    hype_rgb_on: bool,
    /// Screenshot helper: freeze the coin pool mid-flight so the capture catches it.
    shot_coins_frozen: bool,
    /// Per-run seed stream for the coin throw's jitter.
    coin_seed: u32,
    /// Hidden run-scoped combo hype multiplier (DESIGN §2.2 "Combo hype"); never drawn.
    hype: f32,
    /// The run can no longer be saved (docs/chat-triggers.md "Doomed"); latched once per
    /// run for the once-per-run chat trigger. `doomed_t` drives the screen darkening and
    /// tracks the current condition with a fade (see `doomed_alpha`).
    doomed: bool,
    doomed_t: f32,
    /// How long the raw doomed verdict has held without a break.
    doomed_believed_t: f32,
    /// [`DOOMED_CONFIRM_S`]; tests that check the verdict itself set it to 0.
    doomed_confirm_s: f32,
    /// The current doomed verdict was a soft-lock (reachable set closed below the
    /// frontier) rather than an unreachable fall; only this case raises the camera. Only
    /// true after the confirmation delay.
    soft_locked: bool,
    /// The raw soft-lock verdict from the last BFS, held between slow checks. Separate
    /// from `soft_locked` so `update_doomed` can gate the camera on the confirmed case
    /// without wiping the verdict the confirmation timer accumulates.
    soft_lock_raw: bool,
    /// Fixed steps left before the soft-lock BFS runs again (see `SOFT_LOCK_CHECK_STEPS`).
    soft_lock_steps: u32,
    /// Seconds the camera has been rising under a soft-lock (starts after the grace).
    rise_t: f32,
}

impl GameState {
    pub fn new(loadout: Loadout, seed: u64) -> Self {
        let tune = Tuning::default();
        let player = Player::new(Vec2::new(240.0, FLOOR_Y));
        let mut g = GameState {
            loadout,
            tune,
            player,
            platforms: Generator::initial_platforms(),
            power_ups: Vec::new(),
            enemies: Vec::new(),
            particles: Particles::default(),
            generator: Generator::new(seed),
            rng: Rng::new(seed ^ 0x5EED_F00D),
            // The floor sits as far above the bottom edge as on the original 800 canvas.
            cam_top: -render::EXTRA_H,
            cam_extra: 0.0,
            time: 0.0,
            max_climb: 0.0,
            ruler_m: 0,
            stats: RunStats::default(),
            fresh_streak: 0,
            combo_broken: false,
            spring_chain: 0,
            wrap_chain: 0,
            combo_cracks: 0,
            shield_hits: 0,
            shield_equipped_t: None,
            superstar: 0.0,
            energy: 0.0,
            best_m: 0,
            trail_t: 0.0,
            trail_n: 0,
            chat: Danmaku::new(seed ^ 0xC4A7_D4A3),
            hint_t: 0.0,
            steered: false,
            over: false,
            baited: false,
            last_bounce: None,
            enemy_death: false,
            spike_death: false,
            reused: false,
            killer: None,
            death: None,
            dying: None,
            stage: Stage::One,
            shift: None,
            entrance_offset: 0.0,
            entrance_alpha: 1.0,
            viewers_f: viewer_target(0),
            viewer_noise: 0.0,
            peak_viewers: viewer_target(0) as u32,
            event: None,
            debug_event: None,
            event_marks: Vec::new(),
            event_roll_m: EVENT_MIN_M,
            event_cooldown_until_m: 0,
            money_rush_t: 0.0,
            timed_event_next_t: 0.0,
            hype_banner: Vec::new(),
            hype_train: 0,
            hype_tag: String::new(),
            max_hype_train: 0,
            coins: Coins::default(),
            hype_rgb_on: true,
            shot_coins_frozen: false,
            coin_seed: (seed ^ 0xC01D_5EED) as u32,
            hype: 0.0,
            doomed: false,
            doomed_t: 0.0,
            doomed_believed_t: 0.0,
            doomed_confirm_s: DOOMED_CONFIRM_S,
            soft_locked: false,
            soft_lock_raw: false,
            soft_lock_steps: 0,
            rise_t: 0.0,
        };
        g.generate();
        crate::render::background::begin_run(loadout.background, g.cam_top);
        g.chat.set_background(loadout.background);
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

    /// Ambient lines for the run's BGM when it has an `assets/chat/bgm/<id>.md`
    /// (docs/chat-triggers.md "Per-BGM ambient").
    pub fn set_bgm_chat(&mut self, bgm_id: &str) {
        self.chat.set_bgm(bgm_id);
    }

    /// Queue a chat burst right away (debug screenshots).
    pub fn chat_burst(&mut self, pool: danmaku::Pool) {
        self.chat.burst_direct(pool);
    }

    /// CHAT frequency multiplier from the save; a mid-run Settings change takes effect
    /// on the next fixed step.
    pub fn set_chat_frequency(&mut self, multiplier: f32) {
        self.chat.set_frequency(multiplier);
    }

    /// After-death chat keeps ticking while the game-over screen is up.
    pub fn chat_update_after_death(&mut self, dt: f32) {
        self.chat.update(dt, self.height_m(), self.best_m);
        self.tick_hype(dt);
    }

    /// Pinned superchat ticker chips, newest first (empty when none is on screen).
    pub fn hype(&self) -> &[Hype] {
        &self.hype_banner
    }

    /// Hype-train level: consecutive superchats still sharing the ticker, capped.
    pub fn hype_train(&self) -> u32 {
        self.hype_train
    }

    /// Strength of the RGB hype treatment at the current train level (0 below level 2).
    pub fn hype_rgb_intensity(&self) -> f32 {
        if !self.hype_rgb_on {
            return 0.0;
        }
        hype_rgb_intensity(self.hype_train)
    }

    /// Screenshot captures and the banner keep the RGB treatment off; the
    /// `play_superchat` capture turns it back on for the level-9 frame.
    pub fn set_hype_rgb(&mut self, on: bool) {
        self.hype_rgb_on = on;
    }

    /// Cached `HYPE xN` tag drawn at the left of the ticker (empty below two chips).
    pub fn hype_tag(&self) -> &str {
        if self.hype_banner.len() >= 2 {
            &self.hype_tag
        } else {
            ""
        }
    }

    /// The coins in flight from superchat donors (drawn over the playfield).
    pub fn coins(&self) -> &Coins {
        &self.coins
    }

    /// Throw the coins a superchat buys: a few from one side for the smallest payouts,
    /// a burst from both sides, with sparkles, for the biggest (DESIGN §7.3.1).
    fn throw_coins(&mut self, amount: u32) {
        let show = coin_show(amount);
        for i in 0..show.coins {
            let side = if show.both_sides && i % 2 == 0 {
                CoinSide::Right
            } else {
                CoinSide::Left
            };
            let seed = self.seed() ^ self.coin_seed;
            let coin = launch_coin(side, seed, show.sparkle);
            self.coins.push(coin);
        }
    }

    /// A superchat paid out: pin a new chip at the left of the ticker, grow the hype
    /// train and throw its coins. Older chips keep their own timers; past the cap the
    /// oldest drops.
    fn note_superchat(&mut self, n: u32) {
        self.set_hype_train((self.hype_train + 1).min(HYPE_TRAIN_MAX));
        self.max_hype_train = self.max_hype_train.max(self.hype_train);
        self.throw_coins(n);
        let duration = superchat_duration(n);
        self.hype_banner.insert(
            0,
            Hype {
                amount: n,
                tier: superchat_tier(n),
                label: format!("+{n}"),
                duration,
                t_left: duration,
                age: 0.0,
            },
        );
        self.hype_banner.truncate(HYPE_CHIP_MAX);
    }

    /// Count each chip's timer down; a chip disappears when its timer runs out, and
    /// once the row empties the train resets.
    fn tick_hype(&mut self, dt: f32) {
        for h in &mut self.hype_banner {
            h.t_left -= dt;
            h.age += dt;
        }
        self.hype_banner.retain(|h| h.t_left > 0.0);
        if self.hype_banner.is_empty() {
            self.set_hype_train(0);
        }
    }

    /// Set the train level and rebuild its cached tag (`HYPE xN`, empty below 2).
    fn set_hype_train(&mut self, level: u32) {
        self.hype_train = level;
        self.hype_tag = if level > 1 {
            format!("HYPE x{level}")
        } else {
            String::new()
        };
    }

    /// Draw only the danmaku band (the app redraws it over the dimmed playfield).
    pub fn draw_chat(&self, fonts: &Fonts) {
        danmaku::draw(&self.chat, fonts);
    }

    /// `RUN IT BACK`: the death chat is cleared instantly.
    pub fn clear_chat(&mut self) {
        self.chat.clear();
    }

    /// `--screen-shot play`: pin a row of superchats of different tiers so the capture
    /// shows the ticker.
    pub fn shot_superchats(&mut self) {
        for amount in [6, 11, 15, 19] {
            self.note_superchat(amount);
        }
    }

    /// `--screen-shot play_demo`: a short train (HYPE x2) in place of whatever the
    /// setup steps rolled, so the demo reads like an ordinary moment of a run.
    pub fn shot_demo_superchats(&mut self) {
        self.hype_banner.clear();
        self.set_hype_train(0);
        for amount in [7, 12] {
            self.note_superchat(amount);
        }
    }

    /// `--screen-shot play_superchat`: pin a big payout at the hype-train cap, with its
    /// coins advanced to mid-flight so the capture (drawn before the next update) shows
    /// the throw in the air.
    pub fn shot_superchat_throw(&mut self) {
        self.set_hype_train(HYPE_TRAIN_MAX);
        self.max_hype_train = HYPE_TRAIN_MAX;
        self.note_superchat(10);
        self.note_superchat(12);
        self.note_superchat(20);
        for c in self.coins.items_mut() {
            c.age = c.flight * 0.45;
        }
        self.shot_coins_frozen = true;
    }

    /// Capture helper: set the result-screen hype-train stat directly.
    pub fn set_max_hype_train(&mut self, level: u32) {
        self.max_hype_train = level;
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    pub fn stats(&self) -> RunStats {
        let mut s = self.stats;
        s.height_m = self.height_m();
        s.run_seconds = self.dying.map_or(self.time, |d| d.run_time) as u32;
        s.chat_messages = self.chat.message_count();
        s.max_hype_train = self.max_hype_train;
        s.peak_viewers = self.peak_viewers;
        if s.enemies_defeated == 0 {
            s.height_before_first_kill = s.height_m;
        }
        if s.enemies_missed == 0 {
            s.height_before_first_miss = s.height_m;
        }
        if !self.reused {
            s.height_before_first_reuse = s.height_m;
        }
        s
    }

    pub fn height_m(&self) -> u32 {
        (self.max_climb / PX_PER_M).floor() as u32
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
    /// scaled by the hidden combo hype, plus a smoothed random wobble, so it
    /// fluctuates but converges.
    fn update_viewers(&mut self) {
        let target = (viewer_target(self.height_m()) + self.stats.enemies_defeated as f32 * 15.0)
            * (1.0 + self.hype)
            * if self.raid_running() { 2.0 } else { 1.0 };
        self.viewer_noise = (self.viewer_noise
            + self.rng.range_f32(-1.0, 1.0) * target * VIEWER_NOISE * 0.5)
            * 0.90;
        let goal = (target + self.viewer_noise).max(1.0);
        self.viewers_f += (goal - self.viewers_f) * VIEWER_SPRING;
        self.peak_viewers = self.peak_viewers.max(self.viewers_f as u32);
    }

    fn raid_running(&self) -> bool {
        self.event
            .is_some_and(|e| e.kind == EventKind::StreamRaid && e.announced)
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
            power_ups: &mut self.power_ups,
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
        if !self.shot_coins_frozen {
            self.coins.update();
        }
        self.tick_hype(DT);
        if self.over {
            return ev;
        }
        if self.dying.is_some() {
            self.chat.update(DT, self.height_m(), self.best_m);
            self.step_dying(&mut ev);
            return ev;
        }
        if let Some(shift) = &mut self.shift {
            shift.t += DT;
            if shift.holds() {
                self.chat.update(DT, self.height_m(), self.best_m);
                self.step_shift(&mut ev);
                return ev;
            }
            if shift.t - DT < stages::END_S {
                ev.push(GameEvent::MusicResume);
            }
            if !shift.visible() {
                self.shift = None;
            }
        }
        self.superstar = (self.superstar - DT).max(0.0);
        self.energy = (self.energy - DT).max(0.0);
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
        self.superstar_fx();
        self.update_camera();
        self.wake_ghosts();
        self.update_viewers();
        self.chat.set_viewers(self.viewers());
        self.chat.set_combo(self.fresh_streak);
        self.chat.update(DT, self.height_m(), self.best_m);
        // Superchats are the only in-run money (DESIGN §7.3.1): each one pays out on spawn.
        // The hype-train multiplier applies here, after the chat has settled the base
        // amount, so superchat money stays independent of the CHAT frequency setting.
        for (amount, y) in self.chat.take_superchat_spawns() {
            let n = hype_payout(amount, self.hype_train);
            self.stats.superchats += 1;
            self.stats.top_superchat = self.stats.top_superchat.max(n);
            ev.push(GameEvent::SuperchatPaid {
                amount: n,
                hype: self.hype_train,
            });
            self.gain_money(n, Vec2::new(466.0, y), &mut ev);
            self.note_superchat(n);
        }
        self.spawn_trail();
        self.update_event(&mut ev);
        self.generate();
        self.cull();
        self.update_doomed();
        self.check_death(&mut ev);
        self.check_stage(&mut ev);
        ev
    }

    /// Special events (DESIGN §2.7): one rare roll per screen above 1,000 m starts a
    /// gauntlet; when the climb passes its duration the event completes with a surge of
    /// superchats. Money Rush is the exception: it is time-bound, triggered at random
    /// times on its own timer and lasting a fixed number of seconds, so it never waits
    /// on (or pays for) height. Must run before `generate` so new pads follow the theme.
    fn update_event(&mut self, ev: &mut Vec<GameEvent>) {
        let h = self.height_m();
        // `--event <kind>` debug cycle: first 100 m normal, then a forced event, 100 m
        // of normal after it finishes, and so on; otherwise the rare per-screen roll.
        let (min_m, cooldown_m) = match self.debug_event {
            Some(_) => (events::DEBUG_EVENT_MIN_M, events::DEBUG_EVENT_COOLDOWN_M),
            None => (EVENT_MIN_M, EVENT_COOLDOWN_M),
        };
        if let Some(mut active) = self.event {
            // Zone events alert once the player reaches the start line (the same
            // crossing the milestone confetti uses); time-bound ones alert at once,
            // they have no line to reach.
            if !active.announced && (active.time_bound() || h >= active.start_m) {
                active.announced = true;
                self.chat.event_burst(active.kind, 3);
                self.particles.popup(
                    self.player.center() - Vec2::new(0.0, 60.0),
                    active.kind.label(),
                    active.kind.glow(),
                );
                ev.push(GameEvent::Sfx(Sfx::PowerupStart));
            }
            if active.finished(h, self.time) {
                self.event = None;
                self.stats.events_cleared[active.kind.index()] += 1;
                self.generator.set_event(None);
                self.event_cooldown_until_m = h + cooldown_m;
                self.event_roll_m = (h / SCREEN_M + 1) * SCREEN_M;
                if active.time_bound() {
                    self.timed_event_next_t = self.time + events::TIMED_EVENT_COOLDOWN_S;
                }
                self.chat.set_raid(false);
                if active.kind == EventKind::StreamRaid {
                    self.particles.popup(
                        self.player.center() - Vec2::new(0.0, 60.0),
                        "RAID OVER",
                        active.kind.glow(),
                    );
                    return;
                }
                self.chat.superchat_surge(EVENT_SURGE_LINES);
                self.particles.popup(
                    self.player.center() - Vec2::new(0.0, 60.0),
                    "EVENT CLEAR!",
                    pal::GOLD,
                );
                ev.push(GameEvent::Sfx(Sfx::Superchat));

                return;
            }
            if active.kind == EventKind::MoneyRush && active.announced {
                self.money_rush_t += DT;
                while self.money_rush_t >= MONEY_RUSH_TICK_S {
                    self.money_rush_t -= MONEY_RUSH_TICK_S;
                    self.chat.superchat_surge(MONEY_RUSH_PER_TICK);
                }
            }
            self.chat
                .set_raid(active.kind == EventKind::StreamRaid && active.announced);
            self.event = Some(active);
            return;
        }
        // Time-bound events (Money Rush, Stream Raid): one small roll per second at
        // random times above EVENT_MIN_M while no other event runs. Never
        // height-bound, so pausing the climb cannot farm them. The `--event` debug
        // cycle forces them instead.
        if self.debug_event.is_none() && h >= EVENT_MIN_M && self.time >= self.timed_event_next_t {
            self.timed_event_next_t = self.time + events::TIMED_EVENT_ROLL_EVERY_S;
            if self.rng.chance(events::MONEY_RUSH_CHANCE) {
                self.start_event(EventKind::MoneyRush);
                return;
            }
            if self.rng.chance(events::STREAM_RAID_CHANCE) {
                self.start_event(EventKind::StreamRaid);
                return;
            }
        }
        if h < min_m
            || h < self.event_cooldown_until_m
            || (self.debug_event.is_none() && h < self.event_roll_m)
        {
            return;
        }
        if self.debug_event.is_none() {
            self.event_roll_m = (h / SCREEN_M + 1) * SCREEN_M;
            if !self.rng.chance(EVENT_ROLL_CHANCE) {
                return;
            }
        }
        let kind = match self.debug_event {
            Some(d) => d.roll(&mut self.rng),
            None => EventKind::roll(&mut self.rng),
        };
        self.start_event(kind);
    }

    /// Start an event: theme the generator and arm the alert. Zone events also leave
    /// a mark for the ruler's dashed start / checkered finish lines; time-bound events
    /// have no height zone, no lines and no layout theme.
    fn start_event(&mut self, kind: EventKind) {
        self.stats.events_seen[kind.index()] += 1;
        let start_m = if kind.time_bound() {
            self.height_m()
        } else {
            // The zone starts at the generation frontier, where the event-themed
            // pads spawn from now on; the roll itself stays a screen below.
            platforms::height_m_at(self.generator.highest_y()).ceil() as u32
        };
        let active = ActiveEvent::new(kind, &mut self.rng, start_m, self.time);
        if !active.time_bound() {
            // Theme the generator only inside the zone: pads above the finish line
            // generate normal again, so the event stops at the checkered line instead
            // of running on for the generator's lookahead.
            let finish_y = FLOOR_Y - active.end_m() as f32 * PX_PER_M;
            self.generator.set_event(Some((kind, finish_y)));
            self.event_marks.push(active);
        }
        self.event = Some(active);
    }

    /// `--event <kind>` debug mode (owner QA): the forced event cycle replaces the rare
    /// roll. The session never saves while this is on.
    pub fn set_debug_event(&mut self, debug: Option<DebugEvent>) {
        self.debug_event = debug;
    }

    /// The running special event once it is announced, as `(kind, progress 0..1)` for
    /// the screen glow; `None` before the reveal.
    pub fn active_event(&self) -> Option<(EventKind, f32)> {
        self.event
            .filter(|a| a.announced)
            .map(|a| (a.kind, a.progress(self.height_m(), self.time)))
    }

    /// Events rolled this run whose marker lines may still be on screen.
    pub fn event_marks(&self) -> &[ActiveEvent] {
        &self.event_marks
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

    /// What should play over the run BGM right now: the Superstar loop, sped up over
    /// its warning seconds. A refresh lifts the timer out of the warning and back to
    /// the normal tempo.
    pub fn jingle(&self) -> Option<Jingle> {
        if self.superstar <= 0.0 {
            None
        } else if self.superstar <= SUPERSTAR_WARN_S {
            Some(Jingle::SuperstarHurry)
        } else {
            Some(Jingle::Superstar)
        }
    }
}

/// Feet crossed a surface that moved from `prev_top` to `top` this step (up/down movers).
fn crosses_moving(prev_feet: f32, feet: f32, prev_top: f32, top: f32) -> bool {
    prev_feet <= prev_top + LANDING_SLACK && feet >= top
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Pad,
    Spring,
    Spike,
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

    /// Superstar (DESIGN §2.4): every jump after a bounce gets the bumper launch
    /// and salto, never weaker than the pad's own launch.
    fn superstar_launch(&mut self, base_vy: f32) -> f32 {
        if self.superstar > 0.0 {
            self.player.flip = FLIP_TIME;
        } else if self.energy <= 0.0 {
            return base_vy;
        }
        base_vy.min(self.tune.bumper_vy)
    }

    fn land(&mut self, prev_feet: f32, ev: &mut Vec<GameEvent>) {
        let feet = self.player.pos.y;
        let mut hits: Vec<(f32, usize, Hit)> = Vec::new();
        for (i, p) in self.platforms.iter().enumerate() {
            if !p.solid() {
                continue;
            }
            let rise = p.prev_y - p.y;
            if let Some(sx) = p.spring_x() {
                let top = p.y - SPRING_H;
                if crosses_moving(prev_feet, feet, top + rise, top)
                    && self.overlaps_x(sx - SPRING_HALF_W, sx + SPRING_HALF_W)
                {
                    hits.push((top, i, Hit::Spring));
                }
            }
            if let Some(kx) = p.spike_x() {
                let top = p.y - platforms::SPIKE_H;
                let half = platforms::SPIKE_W / 2.0 - SPIKE_FORGIVE;
                if crosses_moving(prev_feet, feet, top + rise, top)
                    && self.overlaps_x(kx - half, kx + half)
                {
                    hits.push((top, i, Hit::Spike));
                }
            }
            let half = platforms::PAD_W / 2.0;
            if crosses_moving(prev_feet, feet, p.prev_y, p.y)
                && self.overlaps_x(p.x - half, p.x + half)
            {
                hits.push((p.y, i, Hit::Pad));
            }
        }
        hits.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (top, i, hit) in hits {
            let kind = self.platforms[i].kind;
            if hit == Hit::Spike && !self.spike_contact(i, ev) {
                return;
            }
            let spring = hit == Hit::Spring;
            if !spring && kind == PlatformKind::BreakImmediately {
                self.shatter_glass(i);
                self.baited = true;
                ev.push(GameEvent::Sfx(Sfx::BreakPad));
                continue;
            }
            self.player.pos.y = top;
            self.baited = false;
            if std::mem::take(&mut self.player.wrapped) {
                self.wrap_chain += 1;
                self.hype = (self.hype + WRAP_JUMP_HYPE).min(HYPE_MAX);
                self.chat.event(ChatEvent::WrapJump);
                let text = if self.wrap_chain >= 2 {
                    format!("WRAP x{}!", self.wrap_chain)
                } else {
                    "WRAP!".to_string()
                };
                self.particles
                    .popup(self.player.pos - Vec2::new(0.0, 80.0), &text, pal::GOLD);
            } else {
                self.wrap_chain = 0;
            }
            if spring {
                // A bunny bounce always extends the combo, even when the pad
                // underneath was already landed on this run.
                self.fresh_streak += 1;
                self.combo_cracks = 0;
                self.note_combo_milestone();
                self.spring_chain += 1;
                self.stats.max_spring_chain = self.stats.max_spring_chain.max(self.spring_chain);
            } else {
                self.spring_chain = 0;
                self.count_fresh_landing(i);
            }
            self.count_spikes_dodged(top);
            if let Some(g) = &mut self.platforms[i].ghost {
                g.t = Some(0.0);
                g.fade = platforms::GHOST_REFADE_S;
            }
            if top < FLOOR_Y && top - self.cam_top > NEAR_DEATH_SCREEN_Y {
                self.chat.event(ChatEvent::NearDeath);
            }
            let feet_pos = self.player.pos;
            let seed = self.seed();
            self.last_bounce = Some((kind, false));
            self.particles.jump_dust(feet_pos, seed);
            if spring {
                let vy = self.superstar_launch(self.tune.spring_vy);
                self.player.bounce(vy);
                let pad = &mut self.platforms[i];
                let sx = pad.spring_x().unwrap_or(pad.x);
                pad.spring = None;
                self.particles.heart_pop(Vec2::new(sx, top), seed);
                if kind == PlatformKind::BreakImmediately {
                    self.shatter_glass(i);
                    ev.push(GameEvent::Sfx(Sfx::BreakPad));
                }
                self.stats.springs_hit += 1;
                if self.spring_chain >= 3 {
                    self.chat.spring_chain(self.spring_chain);
                } else {
                    self.chat.event(ChatEvent::Boost);
                }
                ev.push(GameEvent::Sfx(Sfx::Spring));
                ev.push(GameEvent::Shake(3.0, 0.10));
                self.particles
                    .burst(feet_pos, 8, 220.0, 9.0, pal::LIME, Shape::Star, 0.5, seed);
                let text = if self.spring_chain >= 2 {
                    format!("BUNNY x{}!", self.spring_chain)
                } else {
                    "BUNNY JUMP!".to_string()
                };
                self.particles
                    .popup(feet_pos - Vec2::new(0.0, 50.0), &text, rgb(0x65A30D));
                return;
            }
            match kind {
                PlatformKind::Bumper => {
                    let vy = self.superstar_launch(self.tune.bumper_vy);
                    self.player.bounce(vy);
                    self.player.flip = FLIP_TIME;
                    self.chat.event(ChatEvent::Boost);
                    ev.push(GameEvent::Sfx(Sfx::Bumper));
                    ev.push(GameEvent::Shake(3.0, 0.10));
                }
                PlatformKind::BreakAfterUse => {
                    let vy = self.superstar_launch(self.tune.jump_vy);
                    self.player.bounce(vy);
                    ev.push(GameEvent::Sfx(Sfx::Jump));
                    let p = &mut self.platforms[i];
                    p.bounces_left = p.bounces_left.saturating_sub(1);
                    if p.bounces_left == 0 {
                        p.vanish = Some(0.0);
                        self.last_bounce = Some((kind, true));
                        ev.push(GameEvent::Sfx(Sfx::GhostPad));
                    }
                }
                _ => {
                    let vy = self.superstar_launch(self.tune.jump_vy);
                    self.player.bounce(vy);
                    ev.push(GameEvent::Sfx(Sfx::Jump));
                }
            }
            return;
        }
    }

    /// Fresh-pad streak (docs/chat-triggers.md "Fresh-pad streak rules"): a bounce off a
    /// pad not landed on this run extends the combo. Landing on a used pad cracks the combo
    /// while it is pink or better (the streak holds) and only resets it to 0 once the
    /// consecutive reuses outnumber the tier's cracks ([`combo_crack_allowance`]).
    /// Uncapped. Spring (bunny) bounces bypass this and always extend.
    fn count_fresh_landing(&mut self, i: usize) {
        if self.platforms[i].used && !self.platforms[i].endless {
            if !self.reused {
                self.reused = true;
                self.stats.height_before_first_reuse = self.height_m();
            }
            if self.combo_cracks < combo_crack_allowance(self.fresh_streak) {
                self.combo_cracks += 1;
            } else {
                self.chat.combo_break(self.fresh_streak);
                self.fresh_streak = 0;
                self.combo_broken = true;
                self.combo_cracks = 0;
                self.hype *= 0.5;
            }
        } else {
            self.platforms[i].used = true;
            self.fresh_streak += 1;
            self.combo_cracks = 0;
            self.note_combo_milestone();
        }
    }

    /// Combo milestone: reaching 67 makes the chat surge with SIX SEVEEEEN lines
    /// (docs/chat-triggers.md "Combo 67"). Every fresh step up to the rainbow tier
    /// also feeds the hidden combo hype (DESIGN §2.2 "Combo hype").
    fn note_combo_milestone(&mut self) {
        self.stats.max_combo = self.stats.max_combo.max(self.fresh_streak);
        if !self.combo_broken {
            self.stats.opening_combo = self.fresh_streak;
        }
        if self.fresh_streak <= COMBO_MAX {
            self.hype = (self.hype + HYPE_PER_STEP).min(HYPE_MAX);
        }
        if self.fresh_streak == COMBO_SIX_SEVEN {
            self.chat.combo67_surge();
        }
    }

    /// Landing on spike `i`'s points: a Superstar smashes them, a shield is spent on them
    /// (whatever hits it had left), otherwise the run ends like an enemy hit. Returns
    /// whether the landing goes on as a normal bounce off the pad.
    fn spike_contact(&mut self, i: usize, ev: &mut Vec<GameEvent>) -> bool {
        let at = Vec2::new(
            self.platforms[i].spike_x().unwrap_or(self.platforms[i].x),
            self.platforms[i].y - platforms::SPIKE_H / 2.0,
        );
        let seed = self.seed();
        if self.superstar > 0.0 || self.player.shield || self.player.invulnerable() {
            self.platforms[i].spike = None;
            if self.superstar > 0.0 {
                self.chat.loud(Pool::SpikeSmash);
                ev.push(GameEvent::Sfx(Sfx::EnemyPop));
            } else if self.player.shield {
                self.player.shield = false;
                self.shield_hits = 0;
                self.player.invuln = SHIELD_INVULN;
                self.chat.event(ChatEvent::ShieldLost);
                self.chat.loud(Pool::SpikeSmash);
                ev.push(GameEvent::Sfx(Sfx::ShieldBreak));
                self.particles
                    .popup(at - Vec2::new(0.0, 40.0), "SHIELD!", rgb(0xCA8A04));
            }
            ev.push(GameEvent::Shake(3.0, 0.12));
            self.particles.burst(
                at,
                10,
                220.0,
                6.0,
                rgb(0xCBD5E1),
                Shape::Diamond,
                0.45,
                seed,
            );
            return true;
        }
        self.player.pos.y = self.platforms[i].y - platforms::SPIKE_H;
        self.player.start_tumble();
        self.spike_death = true;
        self.start_dying(DeathAnim::Enemy, ev);
        ev.push(GameEvent::Shake(4.0, 0.14));
        self.particles
            .burst(at, 8, 200.0, 6.0, rgb(0xF87171), Shape::Square, 0.4, seed);
        false
    }

    /// Ghost pads start fading once they are a third of the way down the screen, so
    /// they are seen solid for a while first.
    fn wake_ghosts(&mut self) {
        let from = self.cam_top + render::LOGICAL_H * GHOST_WAKE_FROM;
        let bottom = self.cam_top + render::LOGICAL_H;
        for p in &mut self.platforms {
            if let Some(g) = &mut p.ghost
                && g.t.is_none()
                && p.y > from
                && p.y < bottom
            {
                g.t = Some(0.0);
            }
        }
    }

    /// Spikes dodged: every spiked pad below a landing counts once.
    fn count_spikes_dodged(&mut self, top: f32) {
        for p in &mut self.platforms {
            if let Some(s) = &mut p.spike
                && !s.dodged
                && p.y > top + 1.0
            {
                s.dodged = true;
                self.stats.spikes_dodged += 1;
            }
        }
    }

    /// Start the shatter animation. Chat only reacts to glass if the run dies on it.
    fn shatter_glass(&mut self, i: usize) {
        self.platforms[i].shatter = Some(0.0);
        self.platforms[i].spring = None;
    }

    fn gain_money(&mut self, n: u32, at: Vec2, ev: &mut Vec<GameEvent>) {
        self.stats.superchat_money += n;
        ev.push(GameEvent::MoneyGained(n));
        self.particles
            .popup(at, format!("+{}{n}", render::COIN), rgb(0xDB2777));
    }

    /// Pop enemy `j` (stomp): rewards + particles; removed by `cull`.
    fn defeat(&mut self, j: usize, ev: &mut Vec<GameEvent>) {
        let (kind, at) = (self.enemies[j].kind, self.enemies[j].center());
        self.enemies[j].dead = true;
        self.count_kill(kind);
        self.spring_chain = 0;
        self.chat.event(ChatEvent::EnemyPop);
        ev.push(GameEvent::Sfx(Sfx::EnemyPop));
        let color = match kind {
            EnemyKind::Slime => rgb(0xF87171),
            EnemyKind::Cloud => rgb(0x94A3B8),
            EnemyKind::WingedSlime => rgb(0xA78BFA),
        };
        let seed = self.seed();
        self.particles
            .burst(at, 10, 200.0, 6.0, color, Shape::Square, 0.45, seed);
    }

    fn count_kill(&mut self, kind: EnemyKind) {
        if self.stats.enemies_defeated == 0 {
            self.stats.height_before_first_kill = self.height_m();
        }
        self.stats.enemies_defeated += 1;
        match kind {
            EnemyKind::Slime | EnemyKind::WingedSlime => self.stats.slimes_defeated += 1,
            EnemyKind::Cloud => self.stats.clouds_defeated += 1,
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
            if self.player.vel.y > 0.0 && prev_feet <= c.y {
                self.player.bounce(player::STOMP_VY);
                ev.push(GameEvent::Shake(4.0, 0.14));
                self.stats.enemies_stomped += 1;
                self.defeat(j, ev);
            } else if self.superstar > 0.0 {
                // Superstar: touching an enemy from any direction pops it, no bounce.
                ev.push(GameEvent::Shake(2.0, 0.08));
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
                self.player.invuln = SHIELD_INVULN;
                self.enemies[j].knock_away(self.player.pos.x);
                self.count_kill(self.enemies[j].kind);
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
                self.killer = Some(self.enemies[j].kind);
                self.start_dying(DeathAnim::Enemy, ev);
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
        for (i, p) in self.power_ups.iter().enumerate() {
            if overlaps(prect, p.hit_rect(self.time)) {
                got.push(i);
            }
        }
        for &i in got.iter().rev() {
            let p = self.power_ups.swap_remove(i);
            let at = p.center(self.time);
            match p.kind {
                PowerUpKind::Shield if self.player.shield => {
                    // Already shielded: the extra orb starts (or refreshes) Superstar.
                    self.stats.shields += 1;
                    self.stats.superstars += 1;
                    self.superstar = SUPERSTAR_S;
                    self.chat.superstar();
                    ev.push(GameEvent::Sfx(Sfx::Superstar));
                    ev.push(GameEvent::Shake(2.0, 0.10));
                    self.particles
                        .popup(at - Vec2::new(0.0, 20.0), "SUPERSTAR!", pal::GOLD);
                }
                PowerUpKind::Shield => {
                    self.stats.shields += 1;
                    self.player.shield = true;
                    self.shield_hits = self.tune.shield_hits;
                    self.shield_equipped_t = Some(self.time);
                    self.chat.event(ChatEvent::PowerUp);
                    ev.push(GameEvent::Sfx(Sfx::PowerupStart));
                    self.particles
                        .popup(at - Vec2::new(0.0, 20.0), "SHIELD!", rgb(0xCA8A04));
                }
                PowerUpKind::LastSpurt | PowerUpKind::StudentHalo => {
                    let (kind, total, label) = if p.kind == PowerUpKind::LastSpurt {
                        self.stats.last_spurts += 1;
                        (Flight::LastSpurt, self.tune.last_spurt_time, "LAST SPURT!")
                    } else {
                        self.stats.student_halos += 1;
                        (
                            Flight::StudentHalo,
                            self.tune.student_halo_time,
                            "STUDENT HALO!",
                        )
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
                PowerUpKind::EnergyDrink => {
                    self.stats.energy_drinks += 1;
                    self.energy = ENERGY_S;
                    self.chat.loud(Pool::EnergyDrink);
                    ev.push(GameEvent::Sfx(Sfx::PowerupStart));
                    self.particles
                        .popup(at - Vec2::new(0.0, 20.0), "ENERGY DRINK!", rgb(0x4D7C0F));
                }
                PowerUpKind::GoddessHalo => {
                    self.stats.goddess_halos += 1;
                    let total = self.tune.goddess_halo_time;
                    self.player.power = Some(Power {
                        kind: Flight::GoddessHalo,
                        left: total,
                        total,
                    });
                    self.chat.loud(Pool::GoddessHalo);
                    ev.push(GameEvent::Sfx(Sfx::Superstar));
                    ev.push(GameEvent::Shake(3.0, 0.15));
                    self.particles
                        .popup(at - Vec2::new(0.0, 20.0), "GODDESS HALO!", rgb(0xB45309));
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
            Flight::LastSpurt => {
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
            Flight::StudentHalo => {
                let k = (self.time / 0.15).floor();
                if k != ((self.time - DT) / 0.15).floor() {
                    self.particles
                        .ring(c, 34.0, pal::with_alpha(pal::CYAN, 0.9), 0.45);
                }
            }
            Flight::GoddessHalo => {
                let x = c.x + (particles::hash01(seed, 1) - 0.5) * 70.0;
                let y = c.y + (particles::hash01(seed, 2) - 0.2) * 50.0;
                self.particles
                    .streak(Vec2::new(x, y), Vec2::new(0.0, 900.0), pal::GOLD_LIGHT);
                let k = (self.time / 0.2).floor();
                if k != ((self.time - DT) / 0.2).floor() {
                    self.particles
                        .ring(c, 40.0, pal::with_alpha(pal::GOLD, 0.8), 0.4);
                }
            }
        }
    }

    /// Superstar stars: a steady stream of small gold/white 4-point stars drifting
    /// outward from the character while the effect runs.
    fn superstar_fx(&mut self) {
        if self.superstar <= 0.0 {
            return;
        }
        let k = (self.time / SUPERSTAR_FX_S).floor();
        if k == ((self.time - DT) / SUPERSTAR_FX_S).floor() {
            return;
        }
        let seed = self.seed();
        let c = self.player.center();
        let color = match seed % 3 {
            0 => pal::GOLD,
            1 => pal::GOLD_LIGHT,
            _ => pal::WHITE,
        };
        self.particles
            .burst(c, 2, 90.0, 6.0, color, Shape::Star, 0.6, seed);
    }

    fn update_camera(&mut self) {
        let spurt = self.player.power.is_some();
        self.cam_extra = if spurt {
            (self.cam_extra + JETPACK_CAMERA_RISE_SPEED * DT).min(JETPACK_CAMERA_EXTRA)
        } else {
            (self.cam_extra - JETPACK_CAMERA_SETTLE_SPEED * DT).max(0.0)
        };
        self.cam_top = self
            .cam_top
            .min(self.player.top() - CAMERA_LEAD - self.cam_extra);
        if self.player.tumble.is_none() {
            self.max_climb = self.max_climb.max(FLOOR_Y - self.player.pos.y);
        }
        let now = self.height_m();
        let seed = self.time.to_bits();
        for m in ruler::crossed(self.ruler_m, now) {
            ruler::confetti(&mut self.particles, m, seed.wrapping_add(m));
        }
        self.ruler_m = self.ruler_m.max(now);
        // Drop event marks once their finish line has scrolled off the screen bottom.
        let (lo, _) = ruler::visible_band(self);
        self.event_marks.retain(|m| m.end_m() >= lo);
    }

    /// Trail seeds come from their own counter: drawing from `rng` would let the equipped
    /// trail change the level layout.
    fn spawn_trail(&mut self) {
        let spec = render::trail_spec(self.loadout.trail);
        let rising = self.player.vel.y < -150.0;
        if self.player.tumble.is_none() && (rising || spec.always) {
            self.trail_t += DT;
            while self.trail_t >= spec.interval {
                self.trail_t -= spec.interval;
                self.trail_n = self.trail_n.wrapping_add(1);
                let seed = self.trail_n.wrapping_mul(0x9E37_79B9);
                let at = self.player.pos - Vec2::new(0.0, 6.0);
                self.particles.push_trail(at, seed, spec.life);
            }
        } else {
            self.trail_t = spec.interval;
        }
    }

    fn cull(&mut self) {
        let limit = self.cam_top + CULL_BELOW;
        // An up/down mover stays while the top of its sweep is above the line: it comes
        // back up for a player who jumped off it there.
        self.platforms
            .retain(|p| p.sweep_top() < limit && !p.finished());
        self.power_ups.retain(|p| p.pos.y < limit);
        let alive = !self.over && self.player.tumble.is_none();
        let mut missed = 0;
        self.enemies.retain(|e| {
            let gone = e.pos.y >= limit;
            if gone && alive && !e.dead && e.collidable() {
                missed += 1;
            }
            !e.dead && !gone
        });
        if missed > 0 && self.stats.enemies_missed == 0 {
            self.stats.height_before_first_miss = self.height_m();
        }
        self.stats.enemies_missed += missed;
    }

    /// Doomed (docs/chat-triggers.md): the `doomed` flag latches once per run (for the
    /// once-per-run chat trigger), while `doomed_t` tracks the *current* condition with a
    /// fade so the screen darkening lifts again if a rescue comes into reach (e.g. a
    /// moving pad swinging over).
    fn update_doomed(&mut self) {
        let (believed, soft_lock) = self.doomed_now();
        self.doomed_believed_t = if believed {
            self.doomed_believed_t + DT
        } else {
            0.0
        };
        let now = believed && self.doomed_believed_t >= self.doomed_confirm_s;
        if now && !self.doomed {
            self.doomed = true;
            let vanished = self
                .last_bounce
                .is_some_and(|(kind, spent)| spent && kind == PlatformKind::BreakAfterUse);
            self.chat.doomed(vanished);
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

    /// The current doomed verdict as `(doomed, soft_lock)`. Never doomed with a flight
    /// power-up.
    ///
    /// Falling with no rescue between the feet and the fall line is the plain fall case.
    /// Otherwise the bounce graph decides: if the surfaces in reach form a closed set that
    /// cannot get near the generated frontier, the run is soft-locked and doomed too.
    fn doomed_now(&mut self) -> (bool, bool) {
        if self.over || self.player.power.is_some() || self.superstar > 0.0 {
            return (false, false);
        }
        if self.player.tumble.is_some() {
            return (true, false);
        }
        if self.player.vel.y > 0.0 && !self.rescue_below_fall_line() {
            return (true, false);
        }
        if self.soft_lock_steps == 0 {
            self.soft_lock_raw = !self.chain_reaches_frontier();
            self.soft_lock_steps = SOFT_LOCK_CHECK_STEPS;
        }
        self.soft_lock_steps -= 1;
        (self.soft_lock_raw, self.soft_lock_raw)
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
            // Ordinary glass decoys shatter on contact and are no rescue; ghost pads
            // count while they still have bounces left (they are solid until they vanish).
            if !p.solid() || p.kind == PlatformKind::BreakImmediately {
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
            if e.dead || !e.collidable() {
                continue;
            }
            let r = e.hit_rect();
            if self.rescue_in_band(r.y, feet, fall_y, r.x, r.x + r.w, 0.0) {
                return true;
            }
        }
        false
    }

    /// Can the climb continue? A BFS over the landable surfaces currently in the world
    /// starts from what the current motion can still touch and must land on the highest
    /// generated pad (or a spring on it). `fill` keeps a guaranteed reachable chain from
    /// the floor up to that frontier, so reaching it means the climb can go on; a
    /// reachable set that cannot get there is closed below the climb and can only loop.
    /// Runs on a slow timer (see [`SOFT_LOCK_CHECK_STEPS`]), with stack buffers only.
    fn chain_reaches_frontier(&self) -> bool {
        let mut nodes = [Landable::EMPTY; MAX_LANDABLES];
        let count = self.fill_landables(&mut nodes);
        let nodes = &nodes[..count];
        let Some(top) = nodes
            .iter()
            .filter(|n| n.on_path)
            .map(|n| n.top)
            .reduce(f32::min)
        else {
            return false;
        };
        // `top` is the highest node's top: the frontier pad or a spring that sits on it.
        // Requiring the set to reach that exact height (not just "within one jump apex of
        // it") matters: a loop one apex below a frontier pad that is horizontally out of
        // reach used to read as safe forever.
        let goal_y = top;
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
            let i = queue[head];
            head += 1;
            if nodes[i].top <= goal_y {
                return true;
            }
            let a = nodes[i];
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
                // Glass decoys shatter on contact and cannot launch; ghost pads carry
                // the path upward while they still have bounces left.
                PlatformKind::BreakImmediately => continue,
                PlatformKind::Bumper => self.tune.bumper_vy,
                PlatformKind::BreakAfterUse if p.bounces_left == 0 => continue,
                _ => self.tune.jump_vy,
            };
            let moving = p.kind == PlatformKind::Moving && !p.vertical;
            let (x_lo, x_hi) = if moving {
                (
                    platforms::MOVE_MIN_X - pad_half,
                    platforms::MOVE_MAX_X + pad_half,
                )
            } else {
                (p.x - pad_half, p.x + pad_half)
            };
            if p.vertical {
                // An up/down mover can be caught anywhere along its sweep, and bounces on
                // it ride it up: a node every `LIFT_NODE_STEP` px from its base to its top.
                let mut top = p.base_y;
                while top > p.sweep_top() - 0.5 {
                    push(Landable {
                        top,
                        x_lo,
                        x_hi,
                        launch_vy,
                        on_path: p.guaranteed,
                    });
                    top -= LIFT_NODE_STEP;
                }
            } else {
                push(Landable {
                    top: p.y,
                    x_lo,
                    x_hi,
                    launch_vy,
                    on_path: p.guaranteed,
                });
            }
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
                    on_path: p.guaranteed,
                });
            }
        }
        for e in &self.enemies {
            if e.dead || !e.collidable() {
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
                launch_vy: player::STOMP_VY,
                on_path: false,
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
        // A falling player cannot gain height; a rising one can add its remaining apex
        // (the margin only trims that upward reach, never the drop below).
        let up = (-self.player.vel.y).max(0.0);
        if rise >= 0.0 && rise > up * up / (2.0 * GRAVITY) - SOFT_LOCK_MARGIN {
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
        let Some(t) = airtime(rise, a.launch_vy) else {
            return false;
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
            self.start_dying(DeathAnim::Fall, ev);
        }
    }

    /// The run is lost: freeze the world and play the death animation; `step_dying`
    /// ends the run when it is over.
    fn start_dying(&mut self, anim: DeathAnim, ev: &mut Vec<GameEvent>) {
        if self.dying.is_some() {
            return;
        }
        self.dying = Some(Dying {
            anim,
            t: 0.0,
            run_time: self.time,
        });
        self.superstar = 0.0;
        self.energy = 0.0;
        self.player.power = None;
        self.player.vel = Vec2::ZERO;
        ev.push(GameEvent::Sfx(Sfx::GameOver));
        ev.push(GameEvent::DeathStarted);
        self.end_chat();
    }

    fn step_dying(&mut self, ev: &mut Vec<GameEvent>) {
        let Some(d) = &mut self.dying else {
            return;
        };
        d.t += DT;
        let p = &mut self.player;
        let moving = match d.anim {
            DeathAnim::Fall => {
                if d.t < DEATH_FALL_PAUSE_S {
                    false
                } else {
                    if d.t - DT < DEATH_FALL_PAUSE_S {
                        // Back in from just below the bottom edge.
                        p.pos.x = p.pos.x.clamp(40.0, 440.0);
                        p.pos.y = self.cam_top + render::LOGICAL_H + 70.0;
                        p.vel.y = DEATH_POP_VY;
                    }
                    true
                }
            }
            DeathAnim::Enemy => d.t >= DEATH_FREEZE_S + DEATH_TIP_S,
        };
        if !moving {
            return;
        }
        let vy = p.vel.y;
        p.vel.y = (vy + GRAVITY * DT).min(TERMINAL_VY);
        p.pos.y += (vy + p.vel.y) * 0.5 * DT;
        if p.vel.y > 0.0 && p.top() > self.cam_top + DEATH_OFFSCREEN {
            ev.push(GameEvent::Died);
            self.over = true;
        }
    }

    /// Draw the player `dy` px above its spot at opacity `alpha` (the run intro's
    /// entrance; 0 and 1 once landed).
    pub fn set_entrance(&mut self, dy: f32, alpha: f32) {
        self.entrance_offset = dy;
        self.entrance_alpha = alpha;
    }

    pub fn entrance(&self) -> (f32, f32) {
        (self.entrance_offset, self.entrance_alpha)
    }

    pub fn stage(&self) -> Stage {
        self.stage
    }

    /// The stage transition while it plays or its title fades (`None` otherwise).
    pub fn shift(&self) -> Option<&stages::Shift> {
        self.shift.as_ref()
    }

    /// Height the background is drawn at: its look follows the stage.
    pub fn background_height(&self) -> f32 {
        let h = self.height_m() as f32;
        match &self.shift {
            Some(s) if s.holds() => s.background_height(h),
            _ => stages::background_height(self.stage, h),
        }
    }

    /// Screen y above which the new layout is already revealed during a transition
    /// (pads, pickups and enemies below it are not drawn yet); `None` when all show.
    pub fn reveal_line(&self) -> Option<f32> {
        let s = self
            .shift
            .as_ref()
            .filter(|s| s.holds() && s.regenerated())?;
        Some(s.revealed() * render::LOGICAL_H)
    }

    /// Crossing a stage line starts the transition into the next stage.
    fn check_stage(&mut self, ev: &mut Vec<GameEvent>) {
        if self.over || self.dying.is_some() || self.shift.is_some() {
            return;
        }
        let Some((next, at_m)) = self.stage.next() else {
            return;
        };
        if self.height_m() < at_m {
            return;
        }
        self.shift = Some(stages::Shift::new(self.stage, next));
        self.player.vel = Vec2::ZERO;
        // Flights end here, so the player drops onto the safe pad afterwards.
        self.player.power = None;
        // A themed event never straddles a stage: it simply stops here.
        if self.event.take().is_some() {
            self.generator.set_event(None);
            self.chat.set_raid(false);
        }
        self.event_marks.clear();
        self.event_roll_m = (self.height_m() / SCREEN_M + 1) * SCREEN_M;
        self.chat.new_stage(next);
        ev.push(GameEvent::MusicHold);
        ev.push(GameEvent::Sfx(Sfx::StageBoom));
        ev.push(GameEvent::Shake(5.0, 0.3));
    }

    /// One frozen step of the transition: clear the world bottom to top, then rebuild
    /// it for the new stage (`stages` timeline).
    fn step_shift(&mut self, ev: &mut Vec<GameEvent>) {
        let Some(shift) = self.shift else {
            return;
        };
        let cleared = shift.cleared();
        if cleared > 0.0 && !shift.regenerated() {
            let line = self.cam_top + render::LOGICAL_H * (1.0 - cleared);
            let seed = self.seed();
            let mut poofs = Vec::new();
            self.platforms.retain(|p| {
                let gone = p.y > line;
                if gone {
                    poofs.push(p.center());
                }
                !gone
            });
            // One crumble per frame that loses pads: pads gone in the same frame share it.
            if !poofs.is_empty() {
                ev.push(GameEvent::Sfx(Sfx::BrickBreak));
            }
            self.power_ups.retain(|p| {
                let gone = p.pos.y > line;
                if gone {
                    poofs.push(p.pos);
                }
                !gone
            });
            self.enemies.retain(|e| {
                let gone = e.pos.y > line;
                if gone {
                    poofs.push(e.pos);
                }
                !gone
            });
            for (i, at) in poofs.into_iter().enumerate() {
                self.particles.burst(
                    at,
                    5,
                    160.0,
                    6.0,
                    pal::WHITE,
                    Shape::Diamond,
                    0.4,
                    seed.wrapping_add(i as u32 * 7),
                );
            }
        }
        if shift.regenerated() && self.stage != shift.to {
            self.stage = shift.to;
            self.platforms.clear();
            self.power_ups.clear();
            self.enemies.clear();
            self.place_safe_pad(self.player.pos.x, self.player.pos.y + SAFE_PAD_DROP);
        }
        if shift.regenerated() {
            // A click for each frame the top-down reveal uncovers new pads.
            let before = stages::Shift {
                t: shift.t - DT,
                ..shift
            };
            let (from, to) = (
                before.revealed() * render::LOGICAL_H,
                shift.revealed() * render::LOGICAL_H,
            );
            let placed = self.platforms.iter().any(|p| {
                let y = p.y - self.cam_top;
                y > from && y <= to
            });
            if placed {
                ev.push(GameEvent::Sfx(Sfx::PadClick));
            }
        }
    }

    /// A plain pad at `(x, y)` with nothing on or right above it, then a fresh layout
    /// generated from there for the current stage (stage transitions, debug runs).
    fn place_safe_pad(&mut self, x: f32, y: f32) {
        let x = x.clamp(platforms::STATIC_MIN_X, platforms::STATIC_MAX_X);
        // Fresh, so its first landing neither cracks the combo nor counts as a reuse.
        self.platforms
            .push(Platform::new(PlatformKind::Regular, x, y));
        self.generator.restart_at(x, y, self.stage);
        self.generate();
        // Nothing may sit right above the pad: bouncing on it forever stays safe.
        let side = if x < 240.0 { 1.0 } else { -1.0 };
        let aside = (x + side * (platforms::PAD_W + 30.0))
            .clamp(platforms::STATIC_MIN_X, platforms::STATIC_MAX_X);
        for p in self.platforms.iter_mut().skip(1) {
            let over = p.y < y && p.y > y - SAFE_PAD_HEADROOM;
            let moving_across = p.kind == PlatformKind::Moving && !p.vertical;
            if over && (moving_across || (p.x - x).abs() < platforms::PAD_W + 12.0) {
                if moving_across {
                    p.kind = PlatformKind::Regular;
                    p.speed = 0.0;
                }
                // A pickup hovering on the pad moves with it.
                for pu in &mut self.power_ups {
                    if (pu.pos.x - p.x).abs() < 1.0 && pu.pos.y < p.y && pu.pos.y > p.y - 80.0 {
                        pu.pos.x = aside;
                    }
                }
                p.x = aside;
            }
        }
        self.power_ups.retain(|pu| {
            let over = pu.pos.y < y && pu.pos.y > y - SAFE_PAD_HEADROOM - 40.0;
            !(over && (pu.pos.x - x).abs() < platforms::PAD_W)
        });
    }

    /// Debug run (`--height <m>`): start on a safe pad at `m` meters, already in the
    /// stage of that height, with the layout generated around it.
    pub fn start_at_height(&mut self, m: u32) {
        let pad_y = FLOOR_Y - m as f32 * PX_PER_M;
        self.max_climb = m as f32 * PX_PER_M;
        self.stage = Stage::at(m);
        self.platforms.clear();
        self.power_ups.clear();
        self.enemies.clear();
        self.player.pos = Vec2::new(240.0, pad_y);
        self.player.vel = Vec2::ZERO;
        self.cam_top = self.player.top() - CAMERA_LEAD;
        self.event_roll_m = (m / SCREEN_M + 1) * SCREEN_M;
        self.chat.skip_milestones_below(m);
        self.place_safe_pad(240.0, pad_y);
    }

    /// `--screen-shot` stage captures: a debug-height run at `m`, and with `shift_t` the
    /// transition into the next stage already running, `shift_t` seconds in once the
    /// capture's one second of frames has played.
    pub fn shot_stage(&mut self, m: u32, shift_t: Option<f32>) {
        self.start_at_height(m);
        let (Some(t), Some((_, at_m))) = (shift_t, self.stage.next()) else {
            return;
        };
        self.max_climb = at_m as f32 * PX_PER_M;
        let mut ev = Vec::new();
        self.check_stage(&mut ev);
        if let Some(shift) = &mut self.shift {
            shift.t = t - 1.0;
        }
    }

    /// The death animation's look, while it plays (`None` before and after).
    pub fn death_pose(&self) -> Option<DeathPose> {
        let d = self.dying?;
        Some(match d.anim {
            DeathAnim::Fall => DeathPose {
                rotation: 0.0,
                gray: true,
                flail: Some(d.t),
            },
            DeathAnim::Enemy => {
                let k = ((d.t - DEATH_FREEZE_S) / DEATH_TIP_S).clamp(0.0, 1.0);
                let eased = 1.0 - (1.0 - k) * (1.0 - k);
                DeathPose {
                    // Counter-clockwise for a right-facing player: onto its back.
                    rotation: -90.0 * eased * self.player.facing,
                    gray: true,
                    flail: None,
                }
            }
        })
    }

    /// Start the after-death stream exactly once (also used by `--screen-shot`).
    pub fn end_chat(&mut self) {
        if self.death.is_some() {
            return;
        }
        let ctx = self.context();
        self.death = Some(ctx);
        self.chat.end_run(ctx);
    }

    /// `--screen-shot play_death_*` helper: start the death animation with the player
    /// mid-screen.
    pub fn shot_death(&mut self, anim: DeathAnim) {
        self.player.pos = Vec2::new(300.0, self.cam_top + 420.0);
        self.start_dying(anim, &mut Vec::new());
    }

    /// `--screen-shot play_doomed` helper: skip the confirmation delay so the short
    /// capture window shows the doomed look.
    pub fn shot_skip_doomed_delay(&mut self) {
        self.doomed_confirm_s = 0.0;
    }

    /// `--screen-shot` helper: pretend the run reached `m` meters.
    pub fn shot_height(&mut self, m: u32) {
        self.max_climb = m as f32 * 10.0;
    }

    /// `--screen-shot play_demo` helper: teleport the run to `m` meters mid-climb. The
    /// generator fills the whole column first, so the stage around the camera looks
    /// like a real layout at that height (pads, enemy bands), then a regular pad under
    /// the player keeps the capture window bouncing: its jump apex sits exactly on `m`,
    /// so the HUD meter holds while the fresh-pad combo keeps growing.
    pub fn shot_demo(&mut self, m: u32) {
        let climb = m as f32 * 10.0;
        let jump_apex = self.tune.jump_vy * self.tune.jump_vy / (2.0 * GRAVITY);
        let pad_y = FLOOR_Y - climb + jump_apex;
        self.cam_top = pad_y - jump_apex - HITBOX_H - CAMERA_LEAD;
        self.max_climb = climb;
        self.platforms.clear();
        self.power_ups.clear();
        self.enemies.clear();
        self.generate();
        self.cull();
        // Keep the player's column clear over the bounce band, so a generated pad or
        // power-up can never crack the combo or lift the demo height. Pads there are pushed out to the
        // side instead of deleted, and movers in the band are pinned, which keeps the
        // generated path's spacing (and the doomed detector's route up) mostly intact.
        let band_top = pad_y - jump_apex - HITBOX_H - 40.0;
        let band_bottom = pad_y + 60.0;
        let column = platforms::PAD_W + HITBOX_W;
        for p in &mut self.platforms {
            if p.y <= band_top || p.y >= band_bottom {
                continue;
            }
            if p.speed != 0.0 || p.vertical {
                p.kind = PlatformKind::Regular;
                p.speed = 0.0;
                p.vertical = false;
            }
            if (p.x - 240.0).abs() <= column {
                p.x = 240.0 + (p.x - 240.0).signum() * (column + 8.0);
            }
        }
        let clear_of_band = |y: f32| y < band_top - 80.0 || y > band_bottom + 80.0;
        self.enemies.retain(|e| clear_of_band(e.pos.y));
        self.power_ups.retain(|p| clear_of_band(p.pos.y));
        let mut pad = Platform::new(PlatformKind::Regular, 240.0, pad_y);
        pad.endless = true;
        self.platforms.push(pad);
        self.player.pos = Vec2::new(240.0, pad_y);
        self.player.vel = Vec2::ZERO;
        self.bridge_demo_pad(pad_y, jump_apex, column);
        // A mid-run fresh-pad combo (pink tier, one retry heart) with its hidden hype.
        self.fresh_streak = 42;
        self.combo_cracks = 0;
        self.stats.max_combo = self.stats.max_combo.max(self.fresh_streak);
        self.hype = combo_hype(self.fresh_streak);
        // Viewers already at the height target so the HUD reads right on frame one.
        let target = viewer_target(m) * (1.0 + self.hype);
        self.viewers_f = target;
        self.peak_viewers = target as u32;
        self.stats.superchat_money = 240;
        // The run is already past the early milestones at this height.
        self.chat.shot_skip_milestones();
    }

    /// Clearing the demo column can cut the generated path, which strands the demo pad:
    /// the doomed detector then fires (darkening plus an UNRECOVERABLE chat line) inside
    /// the capture window. Add one stepping-stone pad beside the column, at the first
    /// spot the detector accepts as a route back up to the frontier.
    fn bridge_demo_pad(&mut self, pad_y: f32, jump_apex: f32, column: f32) {
        if self.chain_reaches_frontier() {
            return;
        }
        for frac in [0.5, 0.65, 0.35, 0.8] {
            for side in [-1.0, 1.0] {
                let x = 240.0 + side * (column + 8.0);
                let y = pad_y - jump_apex * frac;
                self.platforms
                    .push(Platform::new(PlatformKind::Regular, x, y));
                if self.chain_reaches_frontier() {
                    return;
                }
                self.platforms.pop();
            }
        }
    }

    /// `--screen-shot play_superstar`: a shield-carrying Superstar mid-climb, with the
    /// demo stage, a fresh look at the glow, stars and timer.
    pub fn shot_superstar(&mut self) {
        self.shot_demo(1200);
        self.player.shield = true;
        self.shield_hits = self.tune.shield_hits;
        self.shield_equipped_t = Some(self.time);
        self.superstar = SUPERSTAR_S - 2.5;
    }

    /// Key into `assets/death_causes.md` for the game over screen's cause line.
    pub fn death_cause_key(&self) -> &'static str {
        match self.context().cause {
            DeathCause::Enemy => match self.killer {
                Some(EnemyKind::Cloud) => "enemy_cloud",
                Some(EnemyKind::WingedSlime) => "enemy_winged_slime",
                _ => "enemy_slime",
            },
            DeathCause::Spike => "spike",
            DeathCause::Doomed => "doomed",
            _ if self.soft_locked => "soft_lock",
            DeathCause::Glass => "glass",
            DeathCause::Fell => "fell",
        }
    }

    /// Death context for the after-death chat (DESIGN §7.3.4), computed once.
    pub fn context(&self) -> DeathContext {
        let height_m = self.height_m();
        let pb = self.best_m >= 100 && height_m > self.best_m;
        let cause = if self.enemy_death {
            DeathCause::Enemy
        } else if self.spike_death {
            DeathCause::Spike
        } else if self.doomed {
            DeathCause::Doomed
        } else if self.baited {
            DeathCause::Glass
        } else {
            DeathCause::Fell
        };
        DeathContext {
            height_m,
            pb,
            short: height_m < 150,
            high: height_m >= 2500 && !pb,
            cause,
            killer: if cause == DeathCause::Enemy {
                self.killer
            } else {
                None
            },
            peak_viewers: self.peak_viewers,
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
        // Coins land on the money counter, so they draw over the HUD bar; the ticker
        // chips afterwards still cover them on the way past.
        hud::draw_coins(self.coins());
        hud::draw_hype(self, fonts);
        if show_touch_hud {
            hud::draw_touch_hud(self);
        }
        sprites::draw_shift(self, fonts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::copy;
    use crate::save::ChatFrequency;

    const LOADOUT: Loadout = Loadout {
        character: "mochi_tan",
        hat: "none",
        trail: "ink_dust",
        skin: "sketchbook_mint",
        background: "sketchbook_page",
        outfit: 0,
    };

    /// Doomed tests check the verdict itself, so the confirmation delay is off here;
    /// `doomed_waits_for_the_confirmation_delay` covers the delay.
    fn with_char(character: &'static str) -> GameState {
        let mut g = GameState::new(
            Loadout {
                character,
                ..LOADOUT
            },
            3,
        );
        g.doomed_confirm_s = 0.0;
        g
    }

    fn with_char_at_seed(seed: u64) -> GameState {
        let mut g = GameState::new(LOADOUT, seed);
        g.doomed_confirm_s = 0.0;
        g
    }

    /// Simulate climbing to `m` meters with the camera pinned like live play, so the
    /// generation frontier sits a fixed distance above the player.
    fn climb_to(g: &mut GameState, m: u32) {
        g.max_climb = m as f32 * PX_PER_M;
        g.cam_top = FLOOR_Y - m as f32 * PX_PER_M - CAMERA_LEAD;
        g.generate();
    }

    #[test]
    fn the_equipped_trail_never_changes_the_level() {
        let run = |trail: &'static str| {
            let mut g = GameState::new(Loadout { trail, ..LOADOUT }, 11);
            for _ in 0..300 {
                g.update(&GameInput::default());
            }
            assert!(
                !g.particles.trail.is_empty() || trail == "ink_dust",
                "{trail}"
            );
            format!("{:?} {:?}", g.player.pos, g.platforms)
        };
        let base = run("ink_dust");
        for trail in ["line", "breadcrumbs", "glitch_blocks"] {
            assert_eq!(run(trail), base, "{trail}");
        }
    }

    #[test]
    fn doomed_waits_for_the_confirmation_delay() {
        let mut g = with_char("mochi_tan");
        g.doomed_confirm_s = DOOMED_CONFIRM_S;
        // Hold the player mid-fall with nothing below, so the verdict holds every step.
        let hold = |g: &mut GameState| empty_fall(g, 240.0, 700.0, 100.0);
        let steps = (DOOMED_CONFIRM_S / DT).round() as usize;
        for _ in 0..steps - 2 {
            hold(&mut g);
            g.update(&GameInput::default());
        }
        assert!(!g.doomed(), "not doomed before the delay");
        assert_eq!(g.doomed_alpha(), 0.0, "no dim before the delay");
        for _ in 0..4 {
            hold(&mut g);
            g.update(&GameInput::default());
        }
        assert!(g.doomed(), "doomed once the verdict held for the delay");
    }

    #[test]
    fn a_break_in_the_verdict_restarts_the_delay() {
        let mut g = with_char("mochi_tan");
        g.doomed_confirm_s = DOOMED_CONFIRM_S;
        g.doomed_believed_t = DOOMED_CONFIRM_S - 0.1;
        // The normal start: pads under the player, so the verdict is false this step.
        g.update(&GameInput::default());
        assert_eq!(g.doomed_believed_t, 0.0);
        assert!(!g.doomed());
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
        g.power_ups.clear();
        g.enemies.clear();
        let mut p = Platform::new(kind, 240.0, FLOOR_Y);
        if spring {
            p.spring = Some(platforms::BunnySpring {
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

    fn spike_pad(g: &mut GameState) {
        single_pad(g, PlatformKind::Regular, false);
        g.platforms[0].spike = Some(platforms::Spike {
            offset: 0.0,
            dodged: false,
        });
    }

    fn run_steps(g: &mut GameState, n: usize) -> Vec<GameEvent> {
        let mut out = Vec::new();
        for _ in 0..n {
            out.extend(g.update(&GameInput::default()));
        }
        out
    }

    #[test]
    fn landing_on_a_spike_kills_like_an_enemy_but_is_not_one() {
        let mut g = with_char("mochi_tan");
        spike_pad(&mut g);
        let ev = run_steps(&mut g, 60);
        assert!(ev.contains(&GameEvent::DeathStarted));
        assert!(g.death_pose().unwrap().gray);
        assert_eq!(g.context().cause, DeathCause::Spike);
        assert_eq!(g.death_cause_key(), "spike");
        assert_eq!(g.stats.enemies_defeated, 0);
        assert_eq!(g.killer, None);
    }

    #[test]
    fn landing_beside_a_spike_or_jumping_up_through_it_is_safe() {
        let mut g = with_char("mochi_tan");
        spike_pad(&mut g);
        g.player.pos.x = 240.0 + 42.0;
        let ev = run_steps(&mut g, 60);
        assert!(!ev.contains(&GameEvent::DeathStarted));
        assert!(g.platforms[0].spike.is_some());

        let mut g = with_char("mochi_tan");
        spike_pad(&mut g);
        g.player.pos = Vec2::new(240.0, FLOOR_Y + 40.0);
        g.player.vel = Vec2::new(0.0, -700.0);
        let ev = run_steps(&mut g, 10);
        assert!(
            !ev.contains(&GameEvent::DeathStarted),
            "rising through is safe"
        );
    }

    #[test]
    fn a_shield_is_spent_on_a_spike_and_both_are_gone() {
        let mut g = with_char("mochi_tan");
        spike_pad(&mut g);
        g.player.shield = true;
        g.shield_hits = 2;
        let ev = run_steps(&mut g, 60);
        assert!(!ev.contains(&GameEvent::DeathStarted));
        assert!(
            !g.player.shield,
            "the whole shield goes, whatever hits it had left"
        );
        assert!(g.platforms[0].spike.is_none());
        assert!(ev.contains(&GameEvent::Sfx(Sfx::ShieldBreak)));
    }

    #[test]
    fn superstar_smashes_a_spike_and_keeps_the_shield() {
        let mut g = with_char("mochi_tan");
        spike_pad(&mut g);
        g.superstar = SUPERSTAR_S;
        g.player.shield = true;
        let ev = run_steps(&mut g, 60);
        assert!(!ev.contains(&GameEvent::DeathStarted));
        assert!(g.platforms[0].spike.is_none());
        assert!(g.player.shield);
        assert_eq!(g.stats.enemies_defeated, 0, "a spike is not an enemy");
    }

    #[test]
    fn a_landing_above_a_spiked_pad_counts_it_dodged_once() {
        let mut g = with_char("mochi_tan");
        spike_pad(&mut g);
        g.platforms
            .push(Platform::new(PlatformKind::Regular, 240.0, FLOOR_Y - 120.0));
        g.platforms[0].x = 60.0;
        g.player.pos = Vec2::new(240.0, FLOOR_Y - 160.0);
        run_steps(&mut g, 200);
        assert!(g.dying.is_none());
        assert_eq!(g.stats.spikes_dodged, 1, "several landings, one spike");
    }

    #[test]
    fn energy_drink_boosts_jumps_without_salto_or_invincibility() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        let normal = apex_after_bounce(&mut g);
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.power_ups.push(PowerUp {
            pos: g.player.center(),
            kind: PowerUpKind::EnergyDrink,
            phase: 0.0,
        });
        g.update(&GameInput::default());
        assert!((g.energy - ENERGY_S).abs() < 0.05);
        assert_eq!(g.stats.energy_drinks, 1);
        let boosted = apex_after_bounce(&mut g);
        assert!(boosted > normal * 1.5, "{boosted} vs {normal}");
        assert_eq!(g.superstar, 0.0);
        assert_eq!(g.player.flip, 0.0, "no salto");
        run_steps(&mut g, (ENERGY_S / DT) as usize);
        assert_eq!(g.energy, 0.0);
    }

    #[test]
    fn goddess_halo_flies_up_fast_for_ten_seconds() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.power_ups.push(PowerUp {
            pos: g.player.center(),
            kind: PowerUpKind::GoddessHalo,
            phase: 0.0,
        });
        g.update(&GameInput::default());
        let power = g.player.power.expect("flying");
        assert_eq!(power.kind, Flight::GoddessHalo);
        assert!((power.left - 10.0).abs() < 0.05);
        assert_eq!(g.stats.goddess_halos, 1);
        let y0 = g.player.pos.y;
        run_steps(&mut g, 60);
        assert!(y0 - g.player.pos.y > 1000.0, "{}", y0 - g.player.pos.y);
    }

    #[test]
    fn a_rising_up_down_pad_catches_a_falling_player() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Moving, false);
        let p = &mut g.platforms[0];
        p.vertical = true;
        p.speed = 400.0;
        p.dir = -1.0;
        p.base_y = FLOOR_Y + 200.0;
        g.player.pos = Vec2::new(240.0, FLOOR_Y - 2.0);
        g.player.vel = Vec2::new(0.0, 10.0);
        let ev = run_steps(&mut g, 3);
        assert!(g.player.vel.y < 0.0, "bounced");
        assert!(ev.contains(&GameEvent::Sfx(Sfx::Jump)));
    }

    #[test]
    fn an_up_down_pad_is_kept_while_the_top_of_its_sweep_is_on_screen() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        let top = g.cam_top + CULL_BELOW - 100.0;
        let mut lift = Platform::new(PlatformKind::Moving, 400.0, top + 300.0);
        lift.vertical = true;
        lift.speed = 100.0;
        lift.base_y = top + platforms::VERTICAL_TRAVEL;
        g.platforms.push(lift);
        g.cull();
        assert!(
            g.platforms.iter().any(|p| p.vertical),
            "below the line but coming back"
        );
        g.platforms.last_mut().unwrap().base_y = g.cam_top + CULL_BELOW + 500.0;
        g.cull();
        assert!(
            !g.platforms.iter().any(|p| p.vertical),
            "its whole sweep is gone"
        );
    }

    #[test]
    fn ghost_pads_fade_once_on_screen_and_flash_back_when_bounced_on() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.platforms[0].ghost = Some(platforms::Ghost {
            t: None,
            fade: platforms::GHOST_FADE_S,
        });
        let ghost = g.platforms[0].ghost;
        for y in [g.cam_top - 300.0, g.cam_top + render::LOGICAL_H * 0.3] {
            g.platforms.push(Platform {
                ghost,
                ..Platform::new(PlatformKind::Regular, 100.0, y)
            });
        }
        g.update(&GameInput::default());
        assert!(g.platforms[0].ghost.unwrap().t.is_some());
        assert!(
            g.platforms[1].ghost.unwrap().t.is_none(),
            "off screen: solid looking"
        );
        assert!(
            g.platforms[2].ghost.unwrap().t.is_none(),
            "top third: solid looking"
        );
        run_steps(&mut g, 60);
        let ghost = g.platforms[0].ghost.unwrap();
        assert_eq!(
            ghost.fade,
            platforms::GHOST_REFADE_S,
            "the bounce flashes it back"
        );
    }

    fn safe_pad_under(g: &GameState) -> &Platform {
        g.platforms
            .iter()
            .filter(|p| p.y >= g.player.pos.y - 1.0 && (p.x - g.player.pos.x).abs() < 30.0)
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .expect("a pad under the player")
    }

    #[test]
    fn stage_lines_play_the_shift_then_bouncing_in_place_is_safe_forever() {
        for (start, to) in [(2496, Stage::Two), (4996, Stage::WorldsEnd)] {
            for seed in 0..100 {
                let mut g = GameState::new(LOADOUT, seed);
                g.start_at_height(start);
                assert!(g.stage() < to);
                let mut n = 0;
                while g.shift().is_none() {
                    g.update(&GameInput::default());
                    n += 1;
                    assert!(n < 600, "seed {seed}: never reached the line");
                }
                assert_eq!(g.player.vel, Vec2::ZERO);
                let frozen = g.player.pos;
                run_steps(&mut g, (stages::LOOK_TO_S / DT) as usize - 4);
                assert_eq!(g.player.pos, frozen, "seed {seed}: frozen");
                run_steps(&mut g, 10);
                assert_eq!(g.stage(), to);
                let pad = safe_pad_under(&g);
                assert_eq!(pad.kind, PlatformKind::Regular);
                assert!(pad.spike.is_none() && pad.spring.is_none() && pad.ghost.is_none());
                let pad_y = pad.y;
                run_steps(&mut g, ((stages::END_S + 1.0) / DT) as usize);
                assert!(g.shift().is_none());
                for _ in 0..(40.0 / DT) as usize {
                    g.update(&GameInput::default());
                    assert!(
                        g.dying.is_none() && !g.over,
                        "{to:?} seed {seed}: died idling on the safe pad: {:?}",
                        g.context().cause
                    );
                }
                assert!(
                    (g.player.pos.y - pad_y).abs() < 250.0,
                    "{to:?} seed {seed}: carried away from the safe pad"
                );
            }
        }
    }

    #[test]
    fn a_stage_shift_holds_the_music_ends_flights_and_plays_its_sounds() {
        let mut g = with_char("mochi_tan");
        g.start_at_height(2499);
        g.player.power = Some(Power {
            kind: Flight::LastSpurt,
            left: 3.0,
            total: 3.0,
        });
        let mut ev = Vec::new();
        while g.shift().is_none() {
            ev = g.update(&GameInput::default());
        }
        assert!(ev.contains(&GameEvent::MusicHold));
        assert!(ev.contains(&GameEvent::Sfx(Sfx::StageBoom)));
        assert!(g.player.power.is_none(), "the flight is over");
        let mut during = Vec::new();
        while g.shift().is_some_and(|s| s.holds()) {
            during.extend(g.update(&GameInput::default()));
        }
        let count = |s: Sfx| during.iter().filter(|e| **e == GameEvent::Sfx(s)).count();
        assert!(count(Sfx::BrickBreak) >= 3, "{}", count(Sfx::BrickBreak));
        assert!(count(Sfx::PadClick) >= 3, "{}", count(Sfx::PadClick));
        // The step that ends the hold brings the music back, once.
        let resumes = during
            .iter()
            .filter(|e| **e == GameEvent::MusicResume)
            .count();
        assert_eq!(resumes, 1);
        assert!(
            !g.update(&GameInput::default())
                .contains(&GameEvent::MusicResume)
        );
        let mut fell = false;
        for _ in 0..60 {
            g.update(&GameInput::default());
            fell |= g.player.vel.y > 0.0;
        }
        assert!(fell, "drops onto the safe pad instead of flying on");
        assert!(g.dying.is_none());
    }

    #[test]
    fn the_climb_before_a_reuse_stops_at_the_first_second_landing() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.shot_height(1234);
        run_steps(&mut g, 30);
        assert_eq!(g.stats().height_before_first_reuse, 1234, "no reuse yet");
        run_steps(&mut g, 80);
        assert_eq!(g.stats().height_before_first_reuse, 1234);
        g.shot_height(2000);
        assert_eq!(
            g.stats().height_before_first_reuse,
            1234,
            "frozen at the reuse"
        );
    }

    #[test]
    fn a_debug_height_run_starts_in_that_stage_without_a_shift() {
        let mut g = with_char("mochi_tan");
        g.start_at_height(3000);
        assert_eq!(g.stage(), Stage::Two);
        assert!(g.height_m() >= 3000);
        assert!(g.shift().is_none());
        assert_eq!(
            g.background_height(),
            stages::background_height(Stage::Two, 3000.0)
        );
        run_steps(&mut g, 60);
        assert!(g.shift().is_none() && g.dying.is_none());
        let pad = safe_pad_under(&g);
        assert_eq!(pad.kind, PlatformKind::Regular);
    }

    #[test]
    fn normal_bounce_reaches_design_apex() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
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
        single_pad(&mut g, PlatformKind::Regular, true);
        let h = apex_after_bounce(&mut g);
        assert!((h - 453.6).abs() < 6.0, "spring apex {h}");
        assert_eq!(g.stats().springs_hit, 1);
    }

    #[test]
    fn a_spring_pops_after_one_bounce() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, true);
        apex_after_bounce(&mut g);
        assert!(g.platforms[0].spring.is_none(), "the used spring is gone");
        let input = GameInput::default();
        while g.player.vel.y >= 0.0 {
            g.update(&input);
        }
        assert_eq!(
            g.stats().springs_hit,
            1,
            "the second landing is a plain pad"
        );
        assert!((g.player.vel.y - g.tune.jump_vy).abs() < 1e-3);
    }

    #[test]
    fn zipline_launches_high_for_every_character() {
        for character in ["mochi_tan", "twin_wan"] {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::Bumper, false);
            let apex = apex_after_bounce(&mut g);
            assert!((apex - 315.0).abs() < 6.0, "{character}: {apex}");
        }
    }

    /// Enough fixed steps for any death animation to finish.
    const DEATH_STEPS: usize = 200;

    /// Step `n` times over a glass pad: (it broke, the player bounced).
    fn run_glass_fall(g: &mut GameState, n: usize) -> (bool, bool) {
        let (mut broke, mut jumped) = (false, false);
        for _ in 0..n {
            let ev = g.update(&GameInput::default());
            broke |= ev.contains(&GameEvent::Sfx(Sfx::BreakPad));
            jumped |= ev.contains(&GameEvent::Sfx(Sfx::Jump));
        }
        (broke, jumped)
    }

    #[test]
    fn breakable_does_not_bounce() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::BreakImmediately, false);
        let (broke, jumped) = run_glass_fall(&mut g, 30);
        assert!(broke && !jumped);
        assert!(g.player.pos.y > FLOOR_Y);
    }

    #[test]
    fn a_pad_landing_ends_the_spring_chain() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.spring_chain = 5;
        for _ in 0..240 {
            if g.update(&GameInput::default())
                .contains(&GameEvent::Sfx(Sfx::Jump))
            {
                break;
            }
        }
        assert_eq!(g.spring_chain, 0);
    }

    #[test]
    fn a_glass_break_alone_stays_out_of_the_chat() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::BreakImmediately, false);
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
        for _ in 0..30 {
            g.update(&GameInput::default());
        }
        assert!(
            !g.chat
                .comments()
                .iter()
                .any(|c| crate::content::copy::cause_glass().contains(&c.text)),
            "glass lines wait for a glass death"
        );
        assert!(g.baited, "the decoy is the last pad touched");
    }

    #[test]
    fn ghost_pad_vanishes_after_bounce_budget() {
        for character in ["mochi_tan", "shore_echo"] {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::BreakAfterUse, false);
            g.platforms[0].bounces_left = 1;
            let mut bounces = 0;
            for _ in 0..400 {
                let ev = g.update(&GameInput::default());
                bounces += ev
                    .iter()
                    .filter(|e| **e == GameEvent::Sfx(Sfx::Jump))
                    .count();
            }
            assert_eq!(bounces, 1, "{character}");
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
    fn steering_respects_max_speed() {
        for character in ["mochi_tan", "gnomie_roo"] {
            let mut g = with_char(character);
            for _ in 0..60 {
                g.update(&GameInput {
                    steer: 1.0,
                    ..Default::default()
                });
            }
            assert!(
                (g.player.vel.x - 380.0).abs() < 0.5,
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
        for _ in 0..DEATH_STEPS {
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
    fn every_character_plays_like_the_starter() {
        let starter = with_char("mochi_tan");
        assert_eq!(starter.tune, Tuning::default());
        assert_eq!(GRAVITY, 1750.0, "sanity: the run physics is loaded");

        // Same seed and the same input sequence must produce the same run for any
        // character: positions, camera, stats and events.
        let run = |character| {
            let mut g = with_char(character);
            let mut trail = Vec::new();
            for step in 0..900 {
                let input = GameInput {
                    steer: [1.0, 0.0, -0.6][(step / 40) % 3],
                    ..Default::default()
                };
                let ev = g.update(&input);
                trail.push((g.player.pos, g.cam_top, g.height_m(), g.stats()));
                if ev.contains(&GameEvent::Died) {
                    break;
                }
            }
            trail
        };
        assert_eq!(run("mochi_tan"), run("twin_wan"));
        assert_eq!(run("mochi_tan"), run("kuji_ra"));
        assert_eq!(run("mochi_tan"), run("beep_ko"));
        assert_eq!(starter.tune, with_char("sensei_chan").tune);
        assert!(!with_char("sensei_chan").player.shield, "no free shield");
    }

    /// Clear the world and drop the player into the empty lower screen (cam_top stays 0,
    /// and the generator only refills above `cam_top - GEN_AHEAD`, so nothing spawns
    /// in the fall band).
    fn empty_fall(g: &mut GameState, x: f32, y: f32, vy: f32) {
        g.platforms.clear();
        g.power_ups.clear();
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
            PlatformKind::Regular,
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
            .push(Platform::new(PlatformKind::Regular, 240.0, 850.0));
        g.update(&GameInput::default());
        assert!(!g.doomed(), "a pad below the fall line is still a rescue");
        assert_eq!(g.doomed_alpha(), 0.0);
    }

    #[test]
    fn not_doomed_while_a_pad_is_reachable() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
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
            .push(Platform::new(PlatformKind::Regular, 240.0, 780.0));
        g.update(&GameInput::default());
        assert!(g.doomed(), "the far pad cannot be reached in the time left");
    }

    fn pad_at(kind: PlatformKind, x: f32, y: f32) -> Platform {
        Platform::new(kind, x, y)
    }

    /// The owner's screenshot layout: two low pads the player can bounce between, then a
    /// gap too tall for a normal jump, then the upper pads. `extra` adds the rescue pad
    /// the screenshot lacked.
    fn soft_lock_layout(g: &mut GameState, extra: Option<Platform>) {
        empty_fall(g, 240.0, 545.0, 0.0);
        g.platforms.extend([
            pad_at(PlatformKind::Regular, 240.0, 800.0),
            pad_at(PlatformKind::Moving, 109.0, 700.0),
            pad_at(PlatformKind::Regular, 240.0, 258.0),
            pad_at(PlatformKind::Moving, 240.0, 322.0),
            pad_at(PlatformKind::BreakImmediately, 300.0, 450.0),
            pad_at(PlatformKind::BreakAfterUse, 240.0, 490.0),
            pad_at(PlatformKind::BreakAfterUse, 240.0, 425.0),
            pad_at(PlatformKind::BreakAfterUse, 240.0, 193.0),
            pad_at(PlatformKind::Regular, 240.0, 700.0),
        ]);
        if let Some(p) = extra {
            g.platforms.push(p);
        }
    }

    /// Regression: the frontier pad used to count as reached as soon as any reachable pad
    /// sat within one jump apex below it, even half a screen sideways. A closed loop under
    /// a horizontally unreachable frontier read as safe forever (the real-run misses).
    #[test]
    fn a_loop_under_an_unreachable_frontier_is_a_soft_lock() {
        let mut g = with_char("mochi_tan");
        empty_fall(&mut g, 300.0, 545.0, 0.0);
        g.platforms.extend([
            pad_at(PlatformKind::Regular, 300.0, 800.0),
            pad_at(PlatformKind::Regular, 300.0, 700.0),
            // One apex above the loop but 240 px to the side: no jump at that height
            // covers it, and nothing else is generated above it.
            pad_at(PlatformKind::Regular, 60.0, 548.0),
        ]);
        for _ in 0..SOFT_LOCK_CHECK_STEPS {
            g.update(&GameInput::default());
        }
        assert!(
            !g.chain_reaches_frontier(),
            "the frontier pad is out of reach"
        );
        assert!(g.doomed(), "the closed loop must doom");
    }

    /// A break-after-use pad with bounces left is a fall rescue; an ordinary glass
    /// decoy shatters on contact and is not.
    #[test]
    fn a_break_pad_with_bounces_left_is_a_fall_rescue_a_glass_decoy_is_not() {
        let mut g = with_char("mochi_tan");
        empty_fall(&mut g, 240.0, 600.0, 200.0);
        let mut pad = pad_at(PlatformKind::BreakAfterUse, 240.0, 760.0);
        pad.bounces_left = 2;
        g.platforms.push(pad);
        assert!(g.rescue_below_fall_line(), "the break pad is a rescue");

        let mut decoy = with_char("mochi_tan");
        empty_fall(&mut decoy, 240.0, 600.0, 200.0);
        decoy
            .platforms
            .push(pad_at(PlatformKind::BreakImmediately, 240.0, 760.0));
        assert!(
            !decoy.rescue_below_fall_line(),
            "an ordinary decoy shatters, no rescue"
        );
    }

    #[test]
    fn soft_lock_dooms_while_bouncing_on_the_low_pad() {
        let mut g = with_char("mochi_tan");
        soft_lock_layout(&mut g, None);
        // Rising off the low pad and falling back onto it: a closed loop below the
        // frontier either way.
        for phase in [0.0, 100.0] {
            g.player.vel = Vec2::new(0.0, phase);
            for _ in 0..SOFT_LOCK_CHECK_STEPS {
                g.update(&GameInput::default());
            }
            assert!(g.doomed(), "phase {phase}: the low loop is a soft-lock");
            assert!(g.soft_locked, "phase {phase}: it is the soft-lock case");
            assert!(g.doomed_alpha() > 0.0);
        }
    }

    #[test]
    fn a_reachable_pad_above_the_soft_lock_saves_it() {
        let mut g = with_char("mochi_tan");
        // 135 px above the low pad: inside the 152 px normal-jump apex, and it chains on
        // to the Moving pad at 322.
        soft_lock_layout(&mut g, Some(pad_at(PlatformKind::Regular, 240.0, 565.0)));
        for _ in 0..30 {
            g.update(&GameInput::default());
        }
        assert!(!g.doomed(), "the rescue pad reopens the climb");
    }

    #[test]
    fn a_spring_on_the_low_pad_saves_it() {
        let mut g = with_char("mochi_tan");
        soft_lock_layout(&mut g, None);
        // A spring's ~454 px launch clears the 310 px gap straight to the Ghost pad at 490.
        let low = g
            .platforms
            .iter_mut()
            .find(|p| p.y == 800.0)
            .expect("low pad");
        low.spring = Some(platforms::BunnySpring {
            offset: 0.0,
            anim: 1.0,
        });
        for _ in 0..30 {
            g.update(&GameInput::default());
        }
        assert!(!g.doomed(), "the spring reaches the upper pads");
    }

    #[test]
    fn soft_lock_confirms_with_the_delay() {
        let mut g = with_char("mochi_tan");
        g.doomed_confirm_s = DOOMED_CONFIRM_S;
        soft_lock_layout(&mut g, None);
        let mut steps = 0;
        while !g.doomed() && steps < 60 * 10 && !g.is_over() {
            g.update(&GameInput::default());
            steps += 1;
        }
        assert!(
            g.doomed(),
            "the soft-lock verdict must hold long enough to confirm; steps={steps}"
        );
        assert!(steps < 60 * 4, "confirmed within a few seconds: {steps}");
    }

    #[test]
    fn soft_lock_raises_camera_until_the_run_ends_as_a_fall() {
        let mut g = with_char("mochi_tan");
        soft_lock_layout(&mut g, None);
        let start_cam = g.cam_top;
        let mut steps = 0;
        while !g.is_over() && steps < 60 * 30 {
            g.update(&GameInput::default());
            steps += 1;
        }
        assert!(g.is_over(), "the rising camera must end the run");
        assert!(g.cam_top < start_cam, "the camera rose");
        // Grace plus the rise: long enough for the dim to land, well under ten seconds.
        assert!(
            (60.0 * 3.0) as usize <= steps && steps <= (60.0 * 9.0) as usize,
            "{steps} steps"
        );
        // The run ends via the fall line, but the doomed state was active, so the
        // tracked cause is Doomed, not a plain Fell.
        assert_eq!(g.death_context().unwrap().cause, DeathCause::Doomed);
    }

    /// Queued + on-screen chat lines.
    fn chat_lines(g: &GameState) -> Vec<&'static str> {
        let queued = g.chat.pending_lines();
        g.chat
            .comments()
            .iter()
            .map(|c| c.text)
            .chain(queued)
            .collect()
    }

    #[test]
    fn doomed_fires_one_sad_burst_per_run() {
        let mut g = with_char("mochi_tan");
        g.set_chat(ChatMemory::default());
        empty_fall(&mut g, 240.0, 700.0, 100.0);
        g.update(&GameInput::default());
        assert!(g.doomed());
        let lines = chat_lines(&g);
        assert!(
            (3..=4).contains(&lines.len()),
            "3-4 doomed lines: {lines:?}"
        );
        assert!(lines.iter().all(|l| copy::doomed().contains(l)));
        // The flag latches, so later steps never queue a second burst.
        g.chat.pending_lines();
        for _ in 0..10 {
            g.update(&GameInput::default());
        }
        assert_eq!(chat_lines(&g).len(), lines.len(), "at most once per run");
    }

    #[test]
    fn doomed_after_a_vanished_one_time_pad_leads_with_a_vanished_line() {
        let mut g = with_char("mochi_tan");
        g.set_chat(ChatMemory::default());
        empty_fall(&mut g, 240.0, 700.0, 100.0);
        g.last_bounce = Some((PlatformKind::BreakAfterUse, true));
        g.update(&GameInput::default());
        assert!(g.doomed());
        let lines = g.chat.pending_lines();
        assert!(
            (3..=4).contains(&lines.len()),
            "3-4 doomed lines: {lines:?}"
        );
        assert!(
            copy::doomed_vanished().contains(&lines[0]),
            "first line comes from the vanished pool: {lines:?}"
        );
        // A normal last bounce keeps the general pool only.
        let mut plain = with_char("mochi_tan");
        plain.set_chat(ChatMemory::default());
        empty_fall(&mut plain, 240.0, 700.0, 100.0);
        plain.last_bounce = Some((PlatformKind::Regular, false));
        plain.update(&GameInput::default());
        let lines = plain.chat.pending_lines();
        assert!(lines.iter().all(|l| copy::doomed().contains(l)));
    }

    #[test]
    fn soft_lock_also_fires_the_doomed_burst_once() {
        let mut g = with_char("mochi_tan");
        g.set_chat(ChatMemory::default());
        soft_lock_layout(&mut g, None);
        let mut fired = false;
        for _ in 0..60 * 30 {
            g.update(&GameInput::default());
            let lines = chat_lines(&g);
            let doomed = lines.iter().filter(|l| copy::doomed().contains(l)).count();
            assert!(doomed <= 4, "the burst never stacks: {lines:?}");
            fired |= doomed > 0;
            if g.is_over() {
                break;
            }
        }
        assert!(fired, "the soft-lock fires Doomed");
        // The run later ends with its own after-death burst, tracked as Doomed.
        assert!(g.is_over());
        assert_eq!(g.death_context().unwrap().cause, DeathCause::Doomed);
    }

    #[test]
    fn fresh_runs_are_never_doomed_by_the_soft_lock_check() {
        for seed in 0..200u64 {
            let mut g = with_char_at_seed(seed);
            assert!(!g.doomed(), "seed {seed}: doomed at spawn");
            for _ in 0..120 {
                g.update(&GameInput::default());
                assert!(!g.doomed(), "seed {seed}: false doom just after spawn");
            }
        }
    }

    /// Wrap-aware horizontal delta from `from` to `to` on the 480 px playfield.
    fn wrap_dx(from: f32, to: f32) -> f32 {
        let d = to - from;
        if d > 240.0 {
            d - 480.0
        } else if d < -240.0 {
            d + 480.0
        } else {
            d
        }
    }

    /// Signed horizontal distance the player can still cover toward `dir` in `t` seconds,
    /// starting from velocity `vx`: full acceleration to max speed, then cruise.
    fn reach_toward(vx: f32, dir: f32, t: f32, tune: &Tuning) -> f32 {
        let v0 = vx * dir;
        let t_acc = ((tune.max_speed - v0) / tune.accel).max(0.0);
        if t <= t_acc {
            v0 * t + 0.5 * tune.accel * t * t
        } else {
            let d = v0 * t_acc + 0.5 * tune.accel * t_acc * t_acc;
            d + tune.max_speed * (t - t_acc)
        }
    }

    /// The x the fuzz bot steers toward: the nearest surface it can still land on this
    /// hop (rise, airtime and horizontal acceleration all considered), preferring the
    /// closest pad above so it never tries to skip a rung of the ladder, else the closest
    /// one below its feet.
    fn bot_target_x(g: &GameState) -> Option<f32> {
        let feet = g.player.pos.y;
        let px = g.player.pos.x;
        let vy = g.player.vel.y;
        let fall_y = g.cam_top + FALL_LINE + HITBOX_H;
        let mut best: Option<(u8, f32, f32)> = None;
        let mut best_x = None;
        let mut consider = |top: f32, x: f32, speed: f32| {
            if top >= fall_y {
                return;
            }
            let rise = feet - top;
            let rank = if rise > 0.0 { 0u8 } else { 1u8 };
            let t = if rank == 0 {
                match airtime(rise, vy) {
                    Some(t) => t,
                    None => return,
                }
            } else {
                fall_time(-rise, vy)
            };
            let dx = wrap_dx(px, x);
            // A falling player can only steer while it drops; a moving pad sweeps toward
            // it meanwhile.
            let sweep = if rank == 1 { speed * t } else { 0.0 };
            if dx.abs() > reach_toward(g.player.vel.x, dx.signum(), t, &g.tune) + sweep {
                return;
            }
            // Above: smallest rise (nearest rung) wins. Below: nearest pad wins.
            let key = if rank == 0 { rise.max(12.0) } else { -rise };
            let better = match best {
                None => true,
                Some((br, bk, bdx)) => {
                    rank < br || (rank == br && (key < bk || (key == bk && dx.abs() < bdx)))
                }
            };
            if better {
                best = Some((rank, key, dx.abs()));
                best_x = Some(x);
            }
        };
        for p in &g.platforms {
            if !p.solid()
                || p.kind == PlatformKind::BreakImmediately
                || (p.kind == PlatformKind::BreakAfterUse && p.bounces_left == 0)
            {
                continue;
            }
            consider(p.y, p.x, p.speed);
            if let Some(sx) = p.spring_x() {
                consider(p.y - SPRING_H, sx, p.speed);
            }
        }
        if vy > 0.0 {
            for e in &g.enemies {
                if e.dead || !e.collidable() {
                    continue;
                }
                let r = e.hit_rect();
                let speed = if e.kind == EnemyKind::Cloud {
                    entities::CLOUD_SPEED
                } else {
                    0.0
                };
                consider(r.y, r.x + r.w / 2.0, speed);
            }
        }
        best_x
    }

    /// One text block describing everything the doomed detector looks at, for fuzz
    /// misses: the player, the camera, the coarse verdicts and the world around them.
    fn doomed_snapshot(g: &GameState) -> String {
        let p = &g.player;
        let mut s = format!(
            "t={:.2}s h={}m cam={:.1} pos=({:.1},{:.1}) vel=({:.1},{:.1}) power={:?} doomed={} soft={} raw={} believed_t={:.2}",
            g.time,
            g.height_m(),
            g.cam_top,
            p.pos.x,
            p.pos.y,
            p.vel.x,
            p.vel.y,
            p.power.map(|pw| pw.kind),
            g.doomed(),
            g.soft_locked,
            g.soft_lock_raw,
            g.doomed_believed_t,
        );
        s += &format!(
            "\n  coast: rescue_below={} chain_reaches={}",
            g.rescue_below_fall_line(),
            g.chain_reaches_frontier(),
        );
        s += &format!("\n  {}", chain_report(g));
        for pl in &g.platforms {
            if pl.y < g.cam_top - 80.0 || pl.y > g.cam_top + CULL_BELOW + 40.0 {
                continue;
            }
            s += &format!(
                "\n  pad {:?} x={:.1} y={:.1} solid={} used={} bounces={} spring={} gtd={}",
                pl.kind,
                pl.x,
                pl.y,
                pl.solid(),
                pl.used,
                pl.bounces_left,
                pl.spring.is_some(),
                pl.guaranteed,
            );
        }
        for e in &g.enemies {
            if e.pos.y < g.cam_top - 80.0 || e.pos.y > g.cam_top + CULL_BELOW + 40.0 {
                continue;
            }
            s += &format!(
                "\n  enemy {:?} x={:.1} y={:.1} dead={} knock={}",
                e.kind,
                e.pos.x,
                e.pos.y,
                e.dead,
                e.knock.is_some(),
            );
        }
        s
    }

    /// Reachability walk with a per-node trace, so a fuzz miss can be classified.
    fn chain_report(g: &GameState) -> String {
        let mut nodes = [Landable::EMPTY; MAX_LANDABLES];
        let count = g.fill_landables(&mut nodes);
        let nodes = &nodes[..count];
        let Some(top) = nodes.iter().map(|n| n.top).reduce(f32::min) else {
            return "chain: no landables".to_string();
        };
        let goal_y = top;
        let fall_y = g.cam_top + FALL_LINE + HITBOX_H + LANDING_SLACK;
        let mut reached = vec![false; count];
        let mut queue = vec![0usize; count];
        let (mut head, mut tail) = (0, 0);
        for (i, n) in nodes.iter().enumerate() {
            if g.touchable(n, fall_y) {
                reached[i] = true;
                queue[tail] = i;
                tail += 1;
            }
        }
        while head < tail {
            let a = nodes[queue[head]];
            head += 1;
            for (j, b) in nodes.iter().enumerate() {
                if !reached[j] && g.nodes_link(&a, b, fall_y) {
                    reached[j] = true;
                    queue[tail] = j;
                    tail += 1;
                }
            }
        }
        let mut s = format!(
            "chain: top={top:.1} goal_y={goal_y:.1} fall_y={fall_y:.1} nodes={count} reached={tail}"
        );
        for (i, n) in nodes.iter().enumerate() {
            let goal = reached[i] && n.top <= goal_y;
            s += &format!(
                "\n    node {i} top={:.1} x={:.1}..{:.1} launch={:.0} touch={} reached={}{}",
                n.top,
                n.x_lo,
                n.x_hi,
                n.launch_vy,
                g.touchable(n, fall_y),
                reached[i],
                if goal { " GOAL" } else { "" },
            );
        }
        s
    }

    /// Outcome of one bot-driven fuzz run.
    #[derive(Default)]
    struct FuzzRun {
        height_m: u32,
        /// No new max height for `FUZZ_STALL_STEPS`, alive, no doom.
        stall_miss: bool,
        /// At that stall the detector itself saw no chain to the frontier, so the 2 s
        /// confirmation should have latched: a missed doom.
        stall_unsafe: bool,
        /// The doomed flag latched and the bot then climbed on anyway: a false doom.
        false_doom: Option<String>,
        dump: String,
    }

    /// 12 s of game time without climbing.
    const FUZZ_STALL_STEPS: usize = 12 * 60;

    /// One bot-driven run. `mistakes` is the per-step chance of a wrong steer (held for
    /// 8-30 steps), so the bot plays like a decent player rather than a solver.
    fn fuzz_play(seed: u64, mistakes: f32, max_steps: usize) -> FuzzRun {
        // Real game timing: the 2 s confirmation stays on, so a verdict that flickers or
        // resets every step shows up as a run that stalls without ever being doomed.
        let mut g = GameState::new(LOADOUT, seed);
        let mut rng = Rng::new(seed ^ 0xF022_9EED);
        let mut steer = 0.0f32;
        let mut mistake_steps = 0usize;
        let mut held: Option<f32> = None;
        let mut last_rise = 0usize;
        let mut best_climb = g.max_climb;
        let mut doomed_at_climb: Option<f32> = None;
        let mut out = FuzzRun::default();
        for step in 0..max_steps {
            if mistake_steps > 0 {
                mistake_steps -= 1;
            } else if rng.chance(mistakes) {
                steer = rng.range_f32(-1.0, 1.0);
                mistake_steps = rng.range_i32(8, 30) as usize;
            } else {
                if held.is_none() {
                    held = bot_target_x(&g);
                }
                steer = match held {
                    Some(tx) => {
                        let dx = wrap_dx(g.player.pos.x, tx);
                        let want = (dx * 7.0).clamp(-g.tune.max_speed, g.tune.max_speed);
                        ((want - g.player.vel.x) / 220.0).clamp(-1.0, 1.0)
                    }
                    None => 0.0,
                };
            }
            let rising_before = g.player.vel.y < 0.0;
            g.update(&GameInput {
                steer,
                ..Default::default()
            });
            // A bounce flips the vertical velocity to rising: re-pick the hop target.
            if !rising_before && g.player.vel.y < 0.0 {
                held = None;
            }
            if g.doomed() && doomed_at_climb.is_none() {
                doomed_at_climb = Some(g.max_climb);
            }
            // The doomed flag is sticky; climbing well past where it latched means the
            // verdict was wrong (the run was still progressing).
            if let Some(dc) = doomed_at_climb
                && g.max_climb > dc + 200.0
            {
                out.false_doom = Some(doomed_snapshot(&g));
                break;
            }
            if g.max_climb > best_climb + 0.5 {
                best_climb = g.max_climb;
                last_rise = step;
            }
            if g.is_over() {
                break;
            }
            if step - last_rise > FUZZ_STALL_STEPS && !g.doomed() {
                out.stall_miss = true;
                out.stall_unsafe = !g.chain_reaches_frontier();
                out.dump = doomed_snapshot(&g);
                break;
            }
        }
        out.height_m = g.height_m();
        out
    }

    /// Play `seeds` and return how many runs stalled while the detector itself said the
    /// climb was closed (the confirmed verdict should have latched). Bot-skill stalls,
    /// where the model still sees a valid chain, are reported but not failures: the bot
    /// is not a solver, only a decent player.
    fn run_fuzz(seeds: std::ops::Range<u64>, mistakes: f32, max_steps: usize) -> (usize, usize) {
        let (mut unsafe_stalls, mut safe_stalls, mut false_dooms) = (0, 0, 0);
        let mut dumps = Vec::new();
        for seed in seeds.clone() {
            let r = fuzz_play(seed, mistakes, max_steps);
            if let Some(ref dump) = r.false_doom {
                false_dooms += 1;
                dumps.push(format!("seed {seed} FALSE_DOOM\n{dump}"));
            }
            if r.stall_miss {
                if r.stall_unsafe {
                    unsafe_stalls += 1;
                } else {
                    safe_stalls += 1;
                }
                dumps.push(format!("seed {seed} STALL h={}m\n{}", r.height_m, r.dump));
            }
        }
        println!(
            "fuzz x{mistakes}: seeds {seeds:?} unsafe_stalls={unsafe_stalls} safe_stalls={safe_stalls} false_dooms={false_dooms}"
        );
        for d in dumps.iter().take(2) {
            println!("---\n{d}");
        }
        (unsafe_stalls, false_dooms)
    }

    /// Regression for the soft-lock confirmation bug: `update_doomed` used to overwrite
    /// the held BFS verdict every step, so the raw verdict was only true on the 1-in-6
    /// BFS frames and `doomed_believed_t` reset to zero in between. The 2 s confirmation
    /// could therefore never be reached and a real soft-lock never latched.
    #[test]
    fn fuzz_finds_no_missed_or_false_doom() {
        let (mut unsafe_stalls, mut false_dooms) = (0, 0);
        for mistakes in [0.0, 0.02, 0.05] {
            let (u, f) = run_fuzz(0..40, mistakes, 60 * 180);
            unsafe_stalls += u;
            false_dooms += f;
        }
        assert_eq!(
            unsafe_stalls, 0,
            "{unsafe_stalls} runs stalled with the climb closed but the doom never latched"
        );
        assert_eq!(
            false_dooms, 0,
            "{false_dooms} runs were flagged doomed and then kept climbing"
        );
    }

    /// Long fuzz sweep for manual inspection: `cargo test -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn fuzz_doomed_detector_sweep() {
        for mistakes in [0.0, 0.02, 0.05, 0.10, 0.16] {
            run_fuzz(0..400, mistakes, 60 * 600);
        }
    }

    #[test]
    fn normal_runs_never_raise_the_camera() {
        for seed in 0..200u64 {
            let mut g = with_char_at_seed(seed);
            for step in 0..240 {
                let input = GameInput {
                    steer: [1.0, 0.0, -0.6][(step / 40) % 3],
                    ..Default::default()
                };
                let before = g.cam_top;
                g.update(&input);
                if g.doomed() {
                    // The blind script can genuinely miss every pad: then it must die soon.
                    let doomed_at = step;
                    for _ in 0..120 {
                        g.update(&input);
                    }
                    assert!(
                        g.is_over(),
                        "seed {seed} step {doomed_at}: false doom\n{}",
                        doomed_snapshot(&g)
                    );
                    break;
                }
                if g.cam_top < before {
                    // Only the camera following the player upward may raise it here.
                    assert!(
                        g.cam_top >= g.player.top() - CAMERA_LEAD - g.cam_extra - 1.0,
                        "seed {seed}: camera rose past the player"
                    );
                }
                if g.is_over() {
                    break;
                }
            }
        }
    }

    #[test]
    fn a_fall_is_always_doomed_and_ends_the_run() {
        let mut g = with_char("beep_ko");
        empty_fall(&mut g, 240.0, 700.0, 500.0);
        g.update(&GameInput::default());
        assert!(g.doomed(), "nothing below the feet");
        g.player.pos = Vec2::new(240.0, FALL_LINE + HITBOX_H + 50.0);
        g.player.vel = Vec2::new(0.0, TERMINAL_VY);
        let mut died = false;
        for _ in 0..DEATH_STEPS {
            died |= g.update(&GameInput::default()).contains(&GameEvent::Died);
        }
        assert!(died && g.is_over());
    }

    #[test]
    fn glass_break_pays_nothing_superchats_are_the_only_money() {
        for character in ["mochi_tan", "shroomi"] {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::BreakImmediately, false);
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
                .filter(|e| matches!(e, GameEvent::SuperchatPaid { .. }))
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
    fn glass_never_bounces_for_any_character() {
        for character in ["hazel_hex", "mochi_tan"] {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::BreakImmediately, false);
            let (_, jumped) = run_glass_fall(&mut g, 60);
            assert!(!jumped, "{character}");
        }
    }

    #[test]
    fn no_character_flips_on_a_plain_pad() {
        for character in ["momo_lop", "mochi_tan"] {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::Regular, false);
            for _ in 0..400 {
                g.update(&GameInput::default());
                assert!(g.player.flip == 0.0, "{character}");
            }
        }
    }

    #[test]
    fn a_broken_shield_never_regenerates() {
        let mut g = with_char("lotl_lulu");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.player.shield = true;
        g.shield_hits = 1;
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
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
        assert!(ev.contains(&GameEvent::Sfx(Sfx::ShieldBreak)));
        assert!(!g.player.shield);
        g.enemies.clear();
        g.platforms.clear();
        g.player.pos = Vec2::new(240.0, 0.0);
        for _ in 0..(25.0 / DT) as u32 {
            if g.is_over() {
                g.over = false;
                g.player.pos = Vec2::new(240.0, g.cam_top + 200.0);
                g.player.tumble = None;
            }
            g.update(&GameInput::default());
        }
        assert!(!g.player.shield);
    }

    #[test]
    fn whale_shield_absorbs_exactly_one_hit() {
        for character in ["kuji_ra", "mochi_tan"] {
            let mut g = with_char(character);
            single_pad(&mut g, PlatformKind::Regular, false);
            g.player.shield = true;
            g.shield_hits = g.tune.shield_hits;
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
            assert!(!g.player.shield, "{character}: one hit breaks it");
        }
    }
    /// Put a shield pickup on the player.
    fn shield_pickup(g: &mut GameState) {
        g.power_ups.push(PowerUp {
            pos: g.player.center(),
            kind: PowerUpKind::Shield,
            phase: 0.0,
        });
    }

    #[test]
    fn shield_orbs_and_superstars_are_counted() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        shield_pickup(&mut g);
        g.update(&GameInput::default());
        shield_pickup(&mut g);
        g.update(&GameInput::default());
        let s = g.stats();
        assert_eq!((s.shields, s.superstars), (2, 1));
    }

    #[test]
    fn opening_combo_stops_at_the_first_break() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        let land = |g: &mut GameState, fresh: bool| {
            g.platforms[0].used = !fresh;
            g.count_fresh_landing(0);
        };
        for _ in 0..3 {
            land(&mut g, true);
        }
        assert_eq!(g.stats().opening_combo, 3);
        land(&mut g, false);
        assert_eq!(g.fresh_streak, 0, "a muted combo resets on a used pad");
        for _ in 0..5 {
            land(&mut g, true);
        }
        assert_eq!(g.stats().max_combo, 5);
        assert_eq!(g.stats().opening_combo, 3);
    }

    #[test]
    fn enemies_scrolling_off_alive_count_as_missed() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        let below = Vec2::new(240.0, g.cam_top + CULL_BELOW + 200.0);
        g.enemies
            .push(Enemy::new(EnemyKind::Cloud, below, 0.0, 1.0));
        let mut knocked = Enemy::new(EnemyKind::Slime, below, 0.0, 1.0);
        knocked.knock_away(0.0);
        g.enemies.push(knocked);
        g.update(&GameInput::default());
        assert!(g.enemies.is_empty());
        assert_eq!(g.stats().enemies_missed, 1, "a shield knock is not a miss");

        g.over = true;
        g.enemies
            .push(Enemy::new(EnemyKind::Cloud, below, 0.0, 1.0));
        g.cull();
        assert_eq!(g.stats().enemies_missed, 1, "nothing is missed after death");
    }

    #[test]
    fn height_before_the_first_kill_and_miss_are_recorded() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.update(&GameInput::default());
        assert_eq!(
            g.stats().height_before_first_kill,
            g.height_m(),
            "no kills yet: the full height counts"
        );
        assert_eq!(
            g.stats().height_before_first_miss,
            g.height_m(),
            "no escapes yet: the full height counts"
        );

        g.count_kill(EnemyKind::Slime);
        let at_kill = g.height_m();
        assert_eq!(g.stats().height_before_first_kill, at_kill);
        g.count_kill(EnemyKind::Cloud);
        assert_eq!(
            g.stats().height_before_first_kill,
            at_kill,
            "only the first kill sets it"
        );

        let below = Vec2::new(240.0, g.cam_top + CULL_BELOW + 200.0);
        g.enemies
            .push(Enemy::new(EnemyKind::Cloud, below, 0.0, 1.0));
        g.cull();
        let at_miss = g.height_m();
        assert_eq!(g.stats().enemies_missed, 1);
        assert_eq!(g.stats().height_before_first_miss, at_miss);
        g.enemies
            .push(Enemy::new(EnemyKind::Cloud, below, 0.0, 1.0));
        g.cull();
        assert_eq!(g.stats().enemies_missed, 2);
        assert_eq!(
            g.stats().height_before_first_miss,
            at_miss,
            "only the first escape sets it"
        );
    }

    #[test]
    fn a_shield_without_one_does_not_start_superstar() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        shield_pickup(&mut g);
        g.update(&GameInput::default());
        assert!(g.player.shield, "the first shield still equips");
        assert_eq!(g.superstar, 0.0);
    }

    #[test]
    fn a_shield_while_shielded_starts_superstar_and_keeps_the_shield() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.player.shield = true;
        g.shield_hits = g.tune.shield_hits;
        shield_pickup(&mut g);
        let ev = g.update(&GameInput::default());
        assert!(g.superstar > 0.0);
        assert!(g.player.shield, "shield and superstar coexist");
        assert!(ev.contains(&GameEvent::Sfx(Sfx::Superstar)));
    }

    #[test]
    fn superstar_refreshes_but_does_not_stack() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.player.shield = true;
        g.superstar = 1.0;
        shield_pickup(&mut g);
        g.update(&GameInput::default());
        assert!((g.superstar - SUPERSTAR_S).abs() < 1e-4, "{}", g.superstar);
    }

    #[test]
    fn superstar_music_hurries_near_the_end_and_a_refresh_slows_it_back() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        assert_eq!(g.jingle(), None);
        g.player.shield = true;
        g.superstar = SUPERSTAR_S;
        assert_eq!(g.jingle(), Some(Jingle::Superstar));
        let steps = ((SUPERSTAR_S - SUPERSTAR_WARN_S) / DT) as usize + 2;
        for _ in 0..steps {
            g.update(&GameInput::default());
        }
        assert_eq!(g.jingle(), Some(Jingle::SuperstarHurry));
        shield_pickup(&mut g);
        g.update(&GameInput::default());
        assert_eq!(
            g.jingle(),
            Some(Jingle::Superstar),
            "refresh resets the tempo"
        );
        g.superstar = 0.0;
        assert_eq!(g.jingle(), None);
    }

    #[test]
    fn superstar_expires_after_its_duration() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.superstar = SUPERSTAR_S;
        for _ in 0..((SUPERSTAR_S / DT) as usize + 5) {
            g.update(&GameInput::default());
        }
        assert_eq!(g.superstar, 0.0);
        assert!(!g.player.shield, "superstar never equips a shield");
    }

    #[test]
    fn superstar_jumps_use_the_bounce_launch_and_flip() {
        for (spring, want) in [(false, Tuning::default().bumper_vy), (true, -1260.0)] {
            let mut g = with_char("mochi_tan");
            single_pad(&mut g, PlatformKind::Regular, spring);
            g.superstar = SUPERSTAR_S;
            let mut launched = None;
            for _ in 0..30 {
                g.update(&GameInput::default());
                if g.player.vel.y < 0.0 {
                    launched = Some(g.player.vel.y);
                    break;
                }
            }
            let vy = launched.expect("landed");
            assert!((vy - want).abs() < 1e-3, "spring {spring}: {vy}");
            let base = if spring {
                g.tune.spring_vy
            } else {
                g.tune.jump_vy
            };
            assert!(vy <= base, "spring {spring}: never lower than the pad");
            assert!(g.player.flip > 0.0, "spring {spring}: salto set");
        }
    }

    #[test]
    fn superstar_touching_an_enemy_pops_it_without_hurting_or_using_the_shield() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.player.shield = true;
        g.shield_hits = g.tune.shield_hits;
        g.superstar = SUPERSTAR_S;
        g.player.pos = Vec2::new(240.0, 600.0);
        g.player.vel = Vec2::ZERO;
        g.enemies.push(Enemy::new(
            EnemyKind::Slime,
            Vec2::new(240.0, 570.0),
            0.0,
            1.0,
        ));
        let mut ev = Vec::new();
        for _ in 0..5 {
            ev.extend(g.update(&GameInput::default()));
        }
        assert!(g.enemies.iter().all(|e| e.dead), "side touch pops it");
        assert_eq!(g.stats().enemies_defeated, 1);
        assert!(ev.contains(&GameEvent::Sfx(Sfx::EnemyPop)));
        assert!(g.player.shield, "the shield stays intact");
        assert!(g.player.tumble.is_none(), "the player is not hurt");
    }

    #[test]
    fn superstar_glass_still_shatters_and_does_not_bounce() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::BreakImmediately, false);
        g.superstar = SUPERSTAR_S;
        let (broke, jumped) = run_glass_fall(&mut g, 30);
        assert!(broke && !jumped);
        assert!(g.player.pos.y > FLOOR_Y);
    }

    #[test]
    fn superstar_overrides_the_doomed_check_and_death_clears_it() {
        let mut g = with_char("mochi_tan");
        empty_fall(&mut g, 240.0, 700.0, 100.0);
        g.superstar = SUPERSTAR_S;
        g.update(&GameInput::default());
        assert!(!g.doomed(), "not doomed while superstar is on");
        g.superstar = 0.0;
        g.player.pos = Vec2::new(240.0, FALL_LINE + HITBOX_H + 50.0);
        g.player.vel = Vec2::new(0.0, TERMINAL_VY);
        for _ in 0..DEATH_STEPS {
            g.update(&GameInput::default());
        }
        assert!(g.is_over());
        assert_eq!(g.superstar, 0.0, "death ends it");
    }

    #[test]
    fn generator_spawns_only_power_up_pickups() {
        let mut generator = Generator::new(77);
        let (mut platforms, mut power_ups, mut enemies) = (Vec::new(), Vec::new(), Vec::new());
        let mut out = Spawns {
            platforms: &mut platforms,
            power_ups: &mut power_ups,
            enemies: &mut enemies,
        };
        generator.fill(FLOOR_Y - 6000.0, false, &mut out);
        assert!(!power_ups.is_empty(), "power-ups still spawn");
        assert!(power_ups.iter().all(|p| matches!(
            p.kind,
            PowerUpKind::LastSpurt | PowerUpKind::StudentHalo | PowerUpKind::Shield
        )));
    }

    #[test]
    fn superchats_pay_out_money_and_play_the_sfx() {
        for character in ["racco", "mochi_tan"] {
            let mut g = with_char(character);
            g.chat.set_viewers(25000);
            g.chat.superchat_surge(8);
            let mut ev = Vec::new();
            for _ in 0..600 {
                ev.extend(g.update(&GameInput::default()));
            }
            let gained = g.stats().superchat_money;
            assert!(gained > 0, "{character}: no superchat paid out");
            assert!(
                ev.iter()
                    .any(|e| matches!(e, GameEvent::SuperchatPaid { .. })),
                "{character}"
            );
            // Base amounts are >= 4 and every character pays the same.
            assert!(gained >= 4, "{character}");
            assert_eq!(g.money(), gained);
            // Every paid superchat is counted, and the top one tracked.
            let s = g.stats();
            assert!(s.superchats >= 1);
            assert!(s.top_superchat >= 4);
            assert!(s.top_superchat <= s.superchat_money);
            assert!(s.chat_messages >= s.superchats);
        }
    }

    #[test]
    fn superchat_payout_pins_ticker_chips() {
        let mut g = with_char("mochi_tan");
        g.chat.superchat_surge(3);
        let mut seen = 0;
        for _ in 0..600 {
            g.update(&GameInput::default());
            seen = seen.max(g.hype().len());
        }
        assert!(seen >= 2, "a surge pins several chips, saw {seen}");
        for c in g.hype() {
            assert!(c.amount >= 4, "chip shows the payout amount");
            assert!(c.t_left > 0.0 && c.t_left <= c.duration);
            assert_eq!(c.label, format!("+{}", c.amount));
        }
        assert!(g.stats().max_hype_train >= 2, "the train counts the draws");
    }

    #[test]
    fn ticker_chips_coexist_newest_first_and_expire_on_their_own_timers() {
        let mut g = with_char("mochi_tan");
        // Small chip first (shortest timer), then a big one (longest).
        g.note_superchat(5);
        g.note_superchat(19);
        let chips = g.hype();
        assert_eq!(chips.len(), 2, "chips coexist instead of combining");
        assert_eq!((chips[0].amount, chips[1].amount), (19, 5), "newest first");
        assert!(chips[0].t_left > chips[1].t_left);
        assert_eq!(chips[0].duration, 20.0);
        assert_eq!(chips[1].duration, 6.0);
        assert!(g.hype_tag().starts_with("HYPE x2"));

        // The small chip's timer lapses first; the big one keeps counting.
        let steps = (6.0 / DT) as usize + 2;
        for _ in 0..steps {
            g.tick_hype(DT);
        }
        assert_eq!(g.hype().len(), 1, "the short chip expires alone");
        assert_eq!(g.hype()[0].amount, 19);
        assert!(g.hype_tag().is_empty(), "the tag needs two or more chips");

        let rest = (20.0 / DT) as usize;
        for _ in 0..rest {
            g.tick_hype(DT);
        }
        assert!(g.hype().is_empty(), "the big chip expires on its own timer");
        assert_eq!(g.hype_train(), 0);
    }

    #[test]
    fn ticker_keeps_the_newest_chips_and_drops_the_oldest_past_the_cap() {
        let mut g = with_char("mochi_tan");
        for _ in 0..HYPE_CHIP_MAX + 4 {
            g.note_superchat(12);
        }
        let chips = g.hype();
        assert_eq!(chips.len(), HYPE_CHIP_MAX, "row is capped");
        assert!(chips.iter().all(|c| c.amount == 12));
        assert_eq!(g.hype_train(), HYPE_TRAIN_MAX, "train level is capped");
        assert_eq!(g.stats().max_hype_train, HYPE_TRAIN_MAX);
    }

    #[test]
    fn hype_multiplier_is_off_below_two_and_caps_at_24_percent() {
        assert_eq!(hype_gain_multiplier(0), 1.0);
        assert_eq!(hype_gain_multiplier(1), 1.0);
        assert!((hype_gain_multiplier(2) - 1.03).abs() < 1e-6);
        assert!((hype_gain_multiplier(5) - 1.12).abs() < 1e-6);
        assert!((hype_gain_multiplier(HYPE_TRAIN_MAX) - 1.24).abs() < 1e-6);
        assert!((hype_gain_multiplier(99) - 1.24).abs() < 1e-6);
        for level in 2..=HYPE_TRAIN_MAX {
            assert!(hype_gain_multiplier(level) > hype_gain_multiplier(level - 1));
        }
        // Payouts round to the nearest coin and never shrink.
        assert_eq!(hype_payout(10, 0), 10);
        assert_eq!(hype_payout(10, 1), 10);
        assert_eq!(hype_payout(100, HYPE_TRAIN_MAX), 124);
        assert_eq!(hype_payout(4, HYPE_TRAIN_MAX), 5);
        assert_eq!(
            hype_payout(1, HYPE_TRAIN_MAX),
            1,
            "at least the base amount"
        );
    }

    #[test]
    fn hype_multiplier_scales_what_actually_pays_out() {
        let mut g = with_char("mochi_tan");
        g.set_hype_train(HYPE_TRAIN_MAX);
        g.chat.set_viewers(25000);
        g.chat.superchat_surge(4);
        let mut paid = Vec::new();
        for _ in 0..240 {
            for e in g.update(&GameInput::default()) {
                if let GameEvent::SuperchatPaid { amount, hype } = e {
                    paid.push((amount, hype));
                }
            }
            if !g.hype().is_empty() {
                break;
            }
        }
        assert!(!paid.is_empty(), "the surge pays out");
        // The chip carries the paid amount, and the hype multiplier raised it over the
        // chat's base roll (which never exceeds rand(4..=11) at the floor height).
        for (amount, _) in &paid {
            assert!(*amount >= 4);
        }
        for chip in g.hype() {
            assert!(paid.iter().any(|(amount, _)| amount == &chip.amount));
        }
    }

    #[test]
    fn superchat_money_is_independent_of_the_chat_frequency() {
        let run = |frequency: f32, hype: u32| {
            let mut g = with_char_at_seed(11);
            g.set_chat_frequency(frequency);
            g.set_hype_train(hype);
            g.chat.set_viewers(25000);
            g.chat.superchat_surge(8);
            for _ in 0..600 {
                g.update(&GameInput::default());
            }
            (g.stats().superchat_money, g.stats().superchats)
        };
        for level in [
            ChatFrequency::None,
            ChatFrequency::Few,
            ChatFrequency::Lot,
            ChatFrequency::Abundant,
        ] {
            assert_eq!(
                run(level.multiplier(), HYPE_TRAIN_MAX),
                run(ChatFrequency::Normal.multiplier(), HYPE_TRAIN_MAX),
                "{level:?}: the hype multiplier rides after the roll"
            );
        }
    }

    #[test]
    fn hype_train_multiplier_raises_the_money_actually_paid() {
        // The first payout of an identical run, before the train has grown from it.
        let first = |hype: u32| {
            let mut g = with_char_at_seed(5);
            g.set_hype_train(hype);
            // A live chip keeps `tick_hype` from resetting the train before the payout.
            g.hype_banner.push(Hype {
                amount: 4,
                tier: 0,
                label: "+4".to_string(),
                duration: 6.0,
                t_left: 6.0,
                age: 0.0,
            });
            g.chat.set_viewers(25000);
            g.chat.superchat_surge(8);
            for _ in 0..600 {
                for e in g.update(&GameInput::default()) {
                    if let GameEvent::SuperchatPaid { amount, .. } = e {
                        return amount;
                    }
                }
            }
            0
        };
        let base = first(0);
        let hot = first(HYPE_TRAIN_MAX);
        assert!(base > 0, "the surge paid nothing");
        assert_eq!(hot, (base as f32 * 1.24).round() as u32);
    }

    #[test]
    fn coin_show_grows_with_the_tier_and_recycles_the_pool() {
        let small = coin_show(4);
        let medium = coin_show(12);
        let big = coin_show(20);
        assert_eq!(
            (small.coins, small.both_sides, small.sparkle),
            (4, false, false)
        );
        assert_eq!((medium.coins, medium.both_sides), (8, true));
        assert_eq!((big.coins, big.both_sides, big.sparkle), (14, true, true));
        let mut coins = Coins::default();
        let coin = |_i: u32| Coin {
            start: Vec2::ZERO,
            vel: Vec2::ZERO,
            age: 0.0,
            flight: 1.0,
            size: 12.0,
            spin: 0.0,
            color: pal::GOLD,
            side: CoinSide::Left,
            sparkle: false,
            alive: true,
        };
        for i in 0..(COIN_CAP as u32 + 10) {
            coins.push(Coin {
                spin: i as f32,
                ..coin(i)
            });
        }
        assert_eq!(coins.len(), COIN_CAP, "the live count is capped");
        assert_eq!(coins.iter().count(), COIN_CAP);
        // The oldest slots were recycled: the newest coin is the one just pushed.
        assert!(coins.iter().any(|c| c.spin == (COIN_CAP as f32 + 9.0)));
        // Coins expire after their flight (plus the fade), freeing their slots.
        for _ in 0..(2.0 / DT) as u32 {
            coins.update();
        }
        assert!(coins.is_empty());
        coins.push(coin(0));
        assert_eq!(coins.len(), 1);
    }

    #[test]
    fn superchat_throw_launches_the_tier_coins_toward_the_chip() {
        let mut g = with_char("mochi_tan");
        let before = g.coins().len();
        g.note_superchat(20);
        assert_eq!(g.coins().len(), before + 14, "big tier throws a burst");
        for c in g.coins().iter() {
            let end =
                c.pos() + c.vel * c.flight + Vec2::new(0.0, 0.5 * 1100.0 * c.flight * c.flight);
            assert!(
                (end.x - COIN_TARGET.x).abs() < 1.0,
                "coins land on the chip: {} vs {}",
                end.x,
                COIN_TARGET.x
            );
            assert!((end.y - COIN_TARGET.y).abs() < 1.0);
        }
    }

    #[test]
    fn hype_rgb_stays_off_until_level_two_then_climbs() {
        assert_eq!(hype_rgb_intensity(0), 0.0);
        assert_eq!(hype_rgb_intensity(1), 0.0);
        assert!(hype_rgb_intensity(2) > 0.0);
        assert!(hype_rgb_intensity(2) < 0.2, "subtle at level 2");
        assert!((hype_rgb_intensity(HYPE_TRAIN_MAX) - 1.0).abs() < 1e-6);
        for level in 3..=HYPE_TRAIN_MAX {
            assert!(hype_rgb_intensity(level) > hype_rgb_intensity(level - 1));
        }
        let mut g = with_char("mochi_tan");
        assert_eq!(g.hype_rgb_intensity(), 0.0, "idle run: no RGB");
        g.set_hype_train(HYPE_TRAIN_MAX);
        assert!(g.hype_rgb_intensity() > 0.9);
        g.set_hype_rgb(false);
        assert_eq!(g.hype_rgb_intensity(), 0.0, "captures keep it off");
    }

    #[test]
    fn ticker_duration_and_tier_grow_with_the_amount() {
        assert_eq!(
            superchat_tier(4),
            0,
            "the floor payout is the smallest tier"
        );
        assert_eq!(superchat_tier(18), 6);
        assert_eq!(
            superchat_tier(40),
            6,
            "the biggest tier absorbs everything above"
        );
        assert_eq!(superchat_duration(4), 6.0);
        assert_eq!(superchat_duration(30), 20.0);
        for lo in 5..30 {
            assert!(
                superchat_duration(lo) >= superchat_duration(lo - 1),
                "durations never shrink as the amount grows"
            );
        }
    }

    #[test]
    fn stomp_pops_slime_and_shield_absorbs_hit() {
        let mut g = with_char("pebbo");
        single_pad(&mut g, PlatformKind::Regular, false);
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
        assert_eq!(g.stats().slimes_defeated, 1);
        assert_eq!(g.stats().clouds_defeated, 0);

        let mut g = with_char("sensei_chan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.player.shield = true;
        g.shield_hits = g.tune.shield_hits;
        g.shield_equipped_t = Some(0.0);
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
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
        single_pad(&mut g, PlatformKind::Regular, false);
        g.set_chat(ChatMemory::default());
        // Run at max activity so chat events always fire (chance = 1.0).
        g.max_climb = 50000.0;
        // The shield is equipped at t=0; advance past 10 s so the break is NOT a
        // quick loss.
        g.player.shield = true;
        g.shield_hits = 1;
        g.shield_equipped_t = Some(0.0);
        for _ in 0..((11.0 / DT) as usize) {
            g.update(&GameInput::default());
        }
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        g.enemies.push(Enemy::new(
            EnemyKind::Slime,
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
            single_pad(&mut g, PlatformKind::Regular, false);
            g.set_chat(ChatMemory::default());
            g.max_climb = 50000.0;
            g.player.shield = true;
            g.shield_hits = 1;
            g.shield_equipped_t = Some(g.time);
            g.player.pos = Vec2::new(240.0, 450.0);
            g.player.vel = Vec2::new(0.0, -300.0);
            g.enemies.push(Enemy::new(
                EnemyKind::Slime,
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
        single_pad(&mut g, PlatformKind::Regular, false);
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        g.enemies.push(Enemy::new(
            EnemyKind::Slime,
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
    fn an_enemy_death_freezes_gray_tips_over_then_drops() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.player.pos = Vec2::new(240.0, 450.0);
        g.player.vel = Vec2::new(0.0, -300.0);
        g.enemies.push(Enemy::new(
            EnemyKind::Slime,
            Vec2::new(240.0, 420.0),
            0.0,
            1.0,
        ));
        let ev = g.update(&GameInput::default());
        assert!(ev.contains(&GameEvent::DeathStarted));
        let hit_at = g.player.pos;
        let enemy_at = g.enemies[0].pos;
        let steps = |s: f32| (s / DT).round() as usize;
        for _ in 0..steps(DEATH_FREEZE_S) - 2 {
            g.update(&GameInput::default());
        }
        let pose = g.death_pose().unwrap();
        assert!(pose.gray && pose.flail.is_none());
        assert_eq!(g.player.pos, hit_at, "frozen in place");
        assert_eq!(g.enemies[0].pos, enemy_at, "the world stands still");
        for _ in 0..steps(DEATH_TIP_S) + 2 {
            g.update(&GameInput::default());
        }
        assert!(
            (g.death_pose().unwrap().rotation.abs() - 90.0).abs() < 1e-3,
            "lying down"
        );
        let mut died = false;
        let mut lowest = hit_at.y;
        for _ in 0..DEATH_STEPS {
            died |= g.update(&GameInput::default()).contains(&GameEvent::Died);
            lowest = lowest.max(g.player.pos.y);
        }
        assert!(lowest > hit_at.y + 300.0, "falls away");
        assert!(died && g.is_over());
    }

    #[test]
    fn a_fall_death_hops_back_into_view_flailing() {
        let mut g = with_char("mochi_tan");
        g.platforms.clear();
        g.player.pos = Vec2::new(240.0, g.cam_top + FALL_LINE + HITBOX_H + 5.0);
        g.player.vel = Vec2::new(0.0, TERMINAL_VY);
        let run_time = g.time;
        assert!(
            g.update(&GameInput::default())
                .contains(&GameEvent::DeathStarted)
        );
        let pose = g.death_pose().unwrap();
        assert!(pose.flail.is_some() && pose.gray);
        let mut highest_screen_top = f32::MAX;
        let mut died = false;
        for _ in 0..DEATH_STEPS {
            died |= g.update(&GameInput::default()).contains(&GameEvent::Died);
            highest_screen_top = highest_screen_top.min(g.player.top() - g.cam_top);
        }
        assert!(
            highest_screen_top < render::LOGICAL_H * 0.6,
            "back in view: {highest_screen_top}"
        );
        assert!(died && g.is_over());
        assert!(
            g.stats().run_seconds <= run_time as u32 + 1,
            "animation is not play time"
        );
    }

    #[test]
    fn spurt_flies_and_chat_fires_once() {
        let mut g = with_char("mochi_tan");
        g.set_chat(ChatMemory::default());
        g.player.power = Some(Power {
            kind: Flight::LastSpurt,
            left: g.tune.last_spurt_time,
            total: g.tune.last_spurt_time,
        });
        let mut steps: usize = 0;
        let mut seen = 0;
        while g.player.power.is_some() {
            g.power_ups.clear();
            g.update(&GameInput::default());
            seen = seen.max(g.chat.comments().len());
            steps += 1;
        }
        assert!(
            steps.abs_diff((g.tune.last_spurt_time / DT).round() as usize) <= 1,
            "{steps}"
        );
        assert_eq!(g.player.vel.y, player::SPURT_EXIT_VY);
        assert!(g.height_m() >= 200, "{}", g.height_m());
        let memory = g.take_chat_memory();
        let used = memory.recent(danmaku::Pool::M250).len();
        // Quiet stream: the 250 m milestone is a 35% roll for one line.
        assert!(used <= 1, "{used} 250m lines");
        assert!(seen <= 2, "{seen} comments while climbing to 250 m");
    }

    #[test]
    fn no_new_enemies_spawn_while_boost_active() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.player.power = Some(Power {
            kind: Flight::LastSpurt,
            left: 30.0,
            total: 30.0,
        });
        // Climb far enough that several enemy bands would normally roll.
        while g.player.power.is_some() && g.height_m() < 1500 {
            g.power_ups.clear();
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
    fn shot_demo_holds_the_demo_height_and_keeps_bouncing() {
        let mut g = with_char("mochi_tan");
        g.shot_demo(1200);
        assert_eq!(g.height_m(), 1200);
        // The `play_demo` capture window: 75 setup steps plus 60 rendered frames.
        for _ in 0..135 {
            g.update(&GameInput::default());
        }
        assert!(!g.is_over(), "the endless pad keeps the demo run alive");
        assert!(!g.doomed(), "the stage keeps a route up from the demo pad");
        assert_eq!(g.height_m(), 1200, "the meter holds at the demo height");
        assert!(
            g.viewers() > 1000,
            "viewers near the 1,200 m target: {}",
            g.viewers()
        );
        assert!(g.fresh_streak >= 42, "combo still up: {}", g.fresh_streak);
        assert!(g.platforms.iter().any(|p| p.endless));
    }

    #[test]
    fn shot_demo_never_strands_the_player() {
        for seed in 0..40 {
            let mut g = with_char_at_seed(seed);
            g.shot_demo(1200);
            for _ in 0..135 {
                g.update(&GameInput::default());
            }
            assert!(!g.doomed(), "seed {seed}: the demo pad is cut off");
            assert_eq!(g.height_m(), 1200, "seed {seed}: the meter moved");
        }
    }

    #[test]
    fn glass_cause_needs_a_decoy_as_the_last_pad() {
        let mut g = with_char("mochi_tan");
        g.shot_height(400);
        g.baited = true;
        assert_eq!(g.context().cause, DeathCause::Glass);
        assert_eq!(g.death_cause_key(), "glass");
        g.baited = false;
        assert_eq!(g.context().cause, DeathCause::Fell);
        g.baited = true;
        g.soft_locked = true;
        assert_eq!(
            g.death_cause_key(),
            "soft_lock",
            "the soft-lock is the real cause"
        );
    }

    #[test]
    fn death_cause_key_names_the_killer_and_the_soft_lock() {
        let mut g = with_char("mochi_tan");
        assert_eq!(g.death_cause_key(), "fell");
        g.soft_locked = true;
        assert_eq!(g.death_cause_key(), "soft_lock");
        g.enemy_death = true;
        g.killer = Some(EnemyKind::Cloud);
        assert_eq!(g.death_cause_key(), "enemy_cloud");
        for key in [
            "fell",
            "soft_lock",
            "doomed",
            "glass",
            "enemy_slime",
            "enemy_cloud",
            "enemy_winged_slime",
            "spike",
        ] {
            assert!(!crate::content::copy::death_cause(key).is_empty(), "{key}");
        }
    }

    #[test]
    fn doomed_state_marks_the_death_cause() {
        let mut g = with_char("mochi_tan");
        g.shot_height(400);
        g.doomed = true;
        assert_eq!(g.context().cause, DeathCause::Doomed);
        assert_eq!(g.death_cause_key(), "doomed");
        // An enemy hit is still the direct killer.
        g.enemy_death = true;
        g.killer = Some(EnemyKind::Slime);
        assert_eq!(g.context().cause, DeathCause::Enemy);
        assert_eq!(g.death_cause_key(), "enemy_slime");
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
        single_pad(&mut g, PlatformKind::Regular, false);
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
    fn fresh_pad_streak_runs_past_the_rainbow_tier() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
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
        assert_eq!(g.fresh_streak, COMBO_MAX, "reaches the rainbow tier");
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
            "sixth consecutive reuse at the rainbow tier resets"
        );
        g.platforms[0].used = false;
        g.fresh_streak = COMBO_MAX;
        bounce_once(&mut g);
        assert_eq!(
            g.fresh_streak,
            COMBO_MAX + 1,
            "no cap past the rainbow tier"
        );
    }

    #[test]
    fn used_pad_cracks_by_combo_tier_before_resetting() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);

        // Muted tier (< 20): a used pad resets immediately.
        g.fresh_streak = 19;
        g.combo_cracks = 0;
        g.platforms[0].used = true;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 0, "muted combo resets on a used pad");

        // Pink tier (20..50): one crack, reset on the second consecutive reuse.
        g.fresh_streak = 20;
        g.combo_cracks = 0;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 20, "pink: first reuse cracks, streak holds");
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 0, "pink: second consecutive reuse resets");

        // Yellow tier (50..99): three cracks, reset on the fourth.
        g.fresh_streak = 50;
        g.combo_cracks = 0;
        for _ in 0..3 {
            g.count_fresh_landing(0);
            assert_eq!(g.fresh_streak, 50, "yellow: cracks hold the streak");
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
    fn combo_counts_past_the_rainbow_tier_and_tracks_the_max() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.fresh_streak = COMBO_MAX;
        g.platforms[0].used = false;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, COMBO_MAX + 1);
        assert_eq!(g.stats().max_combo, COMBO_MAX + 1);
    }

    #[test]
    fn combo_hype_grows_per_fresh_step_up_to_the_rainbow_tier() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        assert_eq!(g.hype, 0.0, "hype starts at 0 each run");
        g.platforms[0].used = false;
        g.count_fresh_landing(0);
        assert!((g.hype - HYPE_PER_STEP).abs() < 1e-6, "one step, one dose");

        g.hype = 0.0;
        g.fresh_streak = COMBO_MAX - 1;
        g.platforms[0].used = false;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, COMBO_MAX);
        assert!(
            (g.hype - HYPE_PER_STEP).abs() < 1e-6,
            "the 100th step counts"
        );

        g.hype = 0.0;
        g.fresh_streak = COMBO_MAX;
        g.platforms[0].used = false;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, COMBO_MAX + 1, "the combo keeps counting");
        assert_eq!(g.hype, 0.0, "steps past 100 add nothing");
    }

    #[test]
    fn combo_hype_halves_on_reset_and_holds_on_a_crack() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        g.hype = 0.6;
        g.fresh_streak = 50; // yellow: three cracks hold the streak
        g.combo_cracks = 0;
        g.platforms[0].used = true;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 50, "cracked");
        assert_eq!(g.hype, 0.6, "a crack leaves hype alone");

        g.fresh_streak = 10; // muted: a used pad resets immediately
        g.combo_cracks = 0;
        g.count_fresh_landing(0);
        assert_eq!(g.fresh_streak, 0, "reset");
        assert!((g.hype - 0.3).abs() < 1e-6, "a reset halves hype");
    }

    #[test]
    fn combo_hype_caps_at_one() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
        for _ in 0..300 {
            g.fresh_streak = 0;
            g.platforms[0].used = false;
            g.count_fresh_landing(0);
        }
        assert_eq!(g.hype, HYPE_MAX, "hype caps at x2 viewers");
    }

    #[test]
    fn combo_hype_lifts_the_viewer_target() {
        let mut plain = with_char_at_seed(7);
        let mut hyped = with_char_at_seed(7);
        plain.max_climb = 10_000.0;
        hyped.max_climb = 10_000.0;
        hyped.hype = HYPE_MAX;
        for _ in 0..1200 {
            plain.update_viewers();
            hyped.update_viewers();
        }
        assert!(
            hyped.viewers() as f32 > plain.viewers() as f32 * 1.5,
            "hype {} -> {} viewers, plain {}",
            HYPE_MAX,
            hyped.viewers(),
            plain.viewers()
        );
    }

    #[test]
    fn fresh_pad_landing_clears_combo_cracks() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::Regular, false);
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
        single_pad(&mut g, PlatformKind::Regular, false);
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
        single_pad(&mut g, PlatformKind::Regular, false);
        for _ in 0..240 {
            let ev = g.update(&GameInput::default());
            if ev.contains(&GameEvent::Sfx(Sfx::Jump)) {
                break;
            }
        }
        assert_eq!(g.fresh_streak, 1, "first landing on a fresh pad");
        assert!(g.platforms[0].used);
        g.platforms[0].spring = Some(platforms::BunnySpring {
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
        single_pad(&mut g, PlatformKind::Regular, true);
        g.fresh_streak = 5;
        for _ in 0..240 {
            let ev = g.update(&GameInput::default());
            if ev.contains(&GameEvent::Sfx(Sfx::Spring)) {
                break;
            }
        }
        assert_eq!(g.stats().springs_hit, 1, "expected a bunny bounce");
        assert_eq!(g.stats().max_spring_chain, 1);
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
        assert!(g.event.is_none(), "no event below 1,000 m");
        assert!(g.active_event().is_none());
    }

    #[test]
    fn event_rolls_above_1000m_but_rarely() {
        // Per-screen chance is small (EVENT_ROLL_CHANCE): over 64 runs x 20 screens
        // (1,280 roll opportunities, ~51 expected) the total must stay near that, and
        // the cooldown keeps one run from stacking events.
        let mut total_rolls = 0u32;
        for seed in 0..64u64 {
            let mut g = GameState::new(
                Loadout {
                    character: "mochi_tan",
                    ..LOADOUT
                },
                seed,
            );
            let mut m = 1000u32;
            for _ in 0..20 {
                m += events::SCREEN_M; // climb one screen per roll
                climb_to(&mut g, m);
                g.update_event(&mut Vec::new());
            }
            let run_rolls: u32 = g.stats().events_seen.iter().sum();
            assert!(
                run_rolls <= 4,
                "cooldown keeps events from stacking in one run (seed {seed}: {run_rolls})"
            );
            total_rolls += run_rolls;
        }
        assert!(
            (20..=90).contains(&total_rolls),
            "events must not occur often: {total_rolls} rolls over 64x20 screens"
        );
    }

    #[test]
    fn event_alert_waits_for_the_start_line_and_completion_surges_superchats() {
        let mut g = with_char("mochi_tan");
        g.timed_event_next_t = f32::MAX; // keep the random time-bound timer out of this test
        let mut started = None;
        for m in 0..6000u32 {
            climb_to(&mut g, m); // climb 1 m per step
            let mut ev = Vec::new();
            g.update_event(&mut ev);
            if let Some(active) = g.event {
                started = Some((active, m, ev));
                break;
            }
        }
        let (active, roll_m, ev) = started.expect("an event must roll eventually above 1,000 m");
        let kind = active.kind;
        assert!(roll_m >= 1000);
        assert_eq!(g.stats().events_seen[kind.index()], 1);
        assert_eq!(g.stats().events_cleared[kind.index()], 0);
        // The event zone starts at the generation frontier, above the roll...
        assert!(
            active.start_m > roll_m,
            "start line at {} must sit above the roll at {roll_m}",
            active.start_m
        );
        // ...so nothing is announced before the player reaches the start line.
        assert!(!active.announced);
        assert!(
            g.active_event().is_none(),
            "no glow before the start line is reached"
        );
        assert!(ev.is_empty(), "no alert at the roll itself");
        let duration_m = active.duration_m;
        assert!((2 * events::SCREEN_M..=5 * events::SCREEN_M).contains(&duration_m));
        assert_eq!(g.event_marks().len(), 1);
        // Reach the start line: the alert and glow fire now, with the event content.
        climb_to(&mut g, active.start_m);
        let mut ev = Vec::new();
        g.update_event(&mut ev);
        let active = g.event.unwrap();
        assert!(active.announced);
        assert!(ev.contains(&GameEvent::Sfx(Sfx::PowerupStart)));
        let (glow_kind, progress) = g
            .active_event()
            .expect("glow once the start line is reached");
        assert_eq!(glow_kind, kind);
        assert!((0.0..=1.0).contains(&progress));
        // Finish it at the checkered line: the surge of superchats pays out.
        climb_to(&mut g, active.end_m() + 1);
        let mut ev = Vec::new();
        g.update_event(&mut ev);
        assert!(g.event.is_none(), "event completed at the finish line");
        assert!(g.active_event().is_none());
        assert_eq!(g.stats().events_cleared[kind.index()], 1);
        assert!(ev.contains(&GameEvent::Sfx(Sfx::Superchat)));
        assert_eq!(
            g.event_cooldown_until_m,
            g.height_m() + events::EVENT_COOLDOWN_M
        );
        // The mark stays around for the ruler until its finish line scrolls off.
        assert_eq!(g.event_marks().len(), 1);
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
    fn event_marks_are_culled_once_the_finish_line_leaves_the_screen() {
        let mut g = with_char("mochi_tan");
        let mark = events::ActiveEvent::new(events::EventKind::EnemySwarm, &mut g.rng, 2000, 0.0);
        g.event_marks.push(mark);
        climb_to(&mut g, 1900);
        g.update_camera();
        assert_eq!(g.event_marks().len(), 1, "finish line still on screen");
        climb_to(&mut g, mark.end_m() + 100);
        g.update_camera();
        assert!(
            g.event_marks().is_empty(),
            "culled once the finish line scrolled off"
        );
    }

    #[test]
    fn money_rush_ticks_forced_superchats_while_active() {
        let mut g = with_char("mochi_tan");
        g.event = Some(events::ActiveEvent {
            kind: events::EventKind::MoneyRush,
            start_m: 1000,
            duration_m: 0,
            start_t: 0.0,
            end_t: 1000.0, // far away: the rush ends on the clock, not at a height
            announced: true,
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
    fn stream_raid_doubles_the_viewer_target_but_money_rush_does_not() {
        let settle = |kind: Option<events::EventKind>| {
            let mut g = with_char("mochi_tan");
            g.max_climb = 20_000.0;
            g.event = kind.map(|kind| events::ActiveEvent {
                kind,
                start_m: 0,
                duration_m: 0,
                start_t: 0.0,
                end_t: 1e9,
                announced: true,
            });
            for _ in 0..900 {
                g.update_viewers();
            }
            g.viewers_f
        };
        let plain = settle(None);
        let raid = settle(Some(events::EventKind::StreamRaid));
        let rush = settle(Some(events::EventKind::MoneyRush));
        assert!(raid > plain * 1.7, "raid {raid} vs plain {plain}");
        assert!(rush < plain * 1.3, "rush {rush} vs plain {plain}");
    }

    #[test]
    fn stream_raid_floods_chat_without_forcing_superchats() {
        let mut g = with_char("mochi_tan");
        g.max_climb = 1100.0 * 10.0;
        g.event = Some(events::ActiveEvent {
            kind: events::EventKind::StreamRaid,
            start_m: 0,
            duration_m: 0,
            start_t: 0.0,
            end_t: 1e9,
            announced: true,
        });
        g.update_event(&mut Vec::new());
        let before = g.chat.comments().len();
        let mut ev = Vec::new();
        for _ in 0..120 {
            g.max_climb += 10.0;
            g.chat.update(DT, g.height_m(), 0);
            g.update_event(&mut ev);
        }
        assert!(
            g.chat.take_superchat_spawns().len() <= 3,
            "raid must not force superchats"
        );
        assert!(
            g.chat.comments().len() > before,
            "raid should flood the chat"
        );
    }

    #[test]
    fn money_rush_alerts_at_once_and_ends_on_the_clock_not_height() {
        let mut g = with_char("mochi_tan");
        g.set_debug_event(Some(events::DebugEvent::Kind(events::EventKind::MoneyRush)));
        climb_to(&mut g, events::DEBUG_EVENT_MIN_M);
        g.update_event(&mut Vec::new());
        let active = g.event.expect("debug cycle forces the money rush at 100 m");
        assert_eq!(active.kind, events::EventKind::MoneyRush);
        assert!(active.time_bound());
        assert!(
            !active.announced,
            "the alert fires on the step after the roll"
        );
        let mut ev = Vec::new();
        g.update_event(&mut ev);
        let active = g.event.unwrap();
        assert!(
            active.announced,
            "time-bound events alert at once, there is no line to reach"
        );
        assert!(ev.contains(&GameEvent::Sfx(Sfx::PowerupStart)));
        assert!(
            g.event_marks().is_empty(),
            "no ruler lines for a time-bound event"
        );
        // It ends on the clock even if the player never climbs again (no farming).
        let h = g.height_m();
        g.time = active.end_t + 0.1;
        let mut ev = Vec::new();
        g.update_event(&mut ev);
        assert!(g.event.is_none(), "money rush ends by time, not height");
        assert_eq!(g.height_m(), h, "the climb never moved");
        assert_eq!(
            g.stats().events_cleared[events::EventKind::MoneyRush.index()],
            1
        );
        assert!(ev.contains(&GameEvent::Sfx(Sfx::Superchat)));
    }

    #[test]
    fn money_rush_rolls_at_random_times_above_1000m() {
        let mut g = with_char("mochi_tan");
        g.event_roll_m = u32::MAX; // disable the per-screen zone roll for this test
        climb_to(&mut g, 1000);
        let mut triggered = None;
        for _ in 0..3000 {
            g.time += events::TIMED_EVENT_ROLL_EVERY_S;
            g.update_event(&mut Vec::new());
            if let Some(active) = g.event {
                triggered = Some(active);
                break;
            }
        }
        let active = triggered.expect("the per-second timer must eventually roll a rush");
        assert!(matches!(
            active.kind,
            events::EventKind::MoneyRush | events::EventKind::StreamRaid
        ));
        assert!(active.time_bound());
        // Announced on the next step even though no start line was ever reached.
        let mut ev = Vec::new();
        g.update_event(&mut ev);
        assert!(g.event.unwrap().announced);
        assert!(ev.contains(&GameEvent::Sfx(Sfx::PowerupStart)));
    }

    #[test]
    fn debug_event_cycles_100m_normal_then_event_forever() {
        let mut g = with_char("mochi_tan");
        g.set_debug_event(Some(events::DebugEvent::Kind(
            events::EventKind::EnemySwarm,
        )));
        // The first 100 m are normal.
        climb_to(&mut g, events::DEBUG_EVENT_MIN_M - 1);
        g.update_event(&mut Vec::new());
        assert!(g.event.is_none(), "no event inside the first 100 m");
        // At 100 m the event is forced, no roll chance involved.
        climb_to(&mut g, events::DEBUG_EVENT_MIN_M);
        g.update_event(&mut Vec::new());
        let first = g.event.expect("debug event triggers at 100 m");
        assert_eq!(first.kind, events::EventKind::EnemySwarm);
        // Finish it: the next 100 m are normal again...
        let end = first.end_m();
        climb_to(&mut g, end + 1);
        g.update_event(&mut Vec::new());
        assert!(g.event.is_none(), "event completed at the finish line");
        assert_eq!(
            g.event_cooldown_until_m,
            end + 1 + events::DEBUG_EVENT_COOLDOWN_M
        );
        climb_to(&mut g, end + events::DEBUG_EVENT_COOLDOWN_M);
        g.update_event(&mut Vec::new());
        assert!(g.event.is_none(), "still quiet inside the 100 m gap");
        // ...then another one triggers, and the cycle repeats.
        climb_to(&mut g, end + 1 + events::DEBUG_EVENT_COOLDOWN_M);
        g.update_event(&mut Vec::new());
        let second = g.event.expect("the cycle repeats after the gap");
        assert_eq!(second.kind, events::EventKind::EnemySwarm);
        assert!(g.event_marks().len() >= 2, "both events leave ruler marks");
    }

    #[test]
    fn debug_event_all_rolls_random_kinds_each_cycle() {
        let mut g = with_char("mochi_tan");
        g.set_debug_event(Some(events::DebugEvent::All));
        let mut seen = 0;
        let mut m = 0u32;
        while m <= 1200 {
            m += 10;
            climb_to(&mut g, m);
            g.update_event(&mut Vec::new());
            if let Some(active) = g.event {
                assert!(events::EVENT_KINDS.contains(&active.kind));
                seen += 1;
                // Run it out so the next cycle can start: zone events end at their
                // finish line, time-bound ones on the clock.
                if active.time_bound() {
                    g.time = active.end_t + 0.1;
                } else {
                    m = active.end_m() + 1;
                    climb_to(&mut g, m);
                }
                g.update_event(&mut Vec::new());
                assert!(g.event.is_none(), "event completed");
            }
        }
        assert!(seen >= 2, "the cycle triggers repeatedly, saw {seen}");
    }

    #[test]
    fn a_two_hit_break_pad_bounces_twice_then_vanishes() {
        let mut g = with_char("mochi_tan");
        single_pad(&mut g, PlatformKind::BreakAfterUse, false);
        g.platforms[0].bounces_left = 2;
        let mut bounces = 0;
        for _ in 0..600 {
            let ev = g.update(&GameInput::default());
            bounces += ev
                .iter()
                .filter(|e| **e == GameEvent::Sfx(Sfx::Jump))
                .count();
            if bounces == 1 {
                assert!(
                    g.platforms[0].solid(),
                    "a two-hit break pad survives its first bounce"
                );
            }
            if bounces >= 2 {
                break;
            }
        }
        assert_eq!(bounces, 2, "the pad bounces once per hit, then breaks");
        assert!(
            g.platforms[0].vanish.is_some(),
            "the last bounce spends the pad"
        );
    }
}
