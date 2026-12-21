//! Niconico-style danmaku chat (DESIGN §7.3): comments scroll right to left through
//! the `y = 68..398` band in non-overlapping lanes. Everything except `draw` is pure
//! simulation so lane allocation, bursts and anti-repetition are unit-testable.
//! `ChatMemory` (recently used lines per pool) outlives a run: the app hands it to each
//! new `GameState` so the same milestone does not replay the same lines.
//!
//! MAINTAIN docs/chat-triggers.md: the owner follows chat behavior there. Any change to a
//! trigger, pool, cooldown, burst size or the activity curve must update that file too.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

use macroquad::color::Color;
use macroquad::math::Rect;

use super::DeathContext;
use super::entities::EnemyKind;
use super::events::{EVENT_KINDS, EventKind};
use super::stages::Stage;
use crate::content::copy;
use crate::render::palette::{self as pal, rgb};
use crate::render::{self, Align, Fonts, v2};
use crate::rng::Rng;

pub const BAND_TOP: f32 = 68.0;
pub const BAND_BOTTOM: f32 = 398.0;
pub const LANES: usize = 11;
pub const LANE_H: f32 = 30.0;
const LANE_JITTER: f32 = 3.0;
/// Comments enter here and leave once `x + width < EXIT_X`.
pub const ENTRY_X: f32 = 486.0;
pub const EXIT_X: f32 = -12.0;
/// Horizontal gap kept between comments sharing a lane.
pub const GAP: f32 = 24.0;
pub const MAX_ACTIVE: usize = 14;
const SIX_SEVEN_LINE: &str = "SIX SEVEEEEN";
const SIX_SEVEN_MIN: usize = 2;
const DUR_MIN: f32 = 3.55;
const DUR_MAX: f32 = 4.45;
pub const OUTLINE: f32 = 1.8;
/// Comment text sizes: the common one first, then the small and the big one.
const COMMENT_SIZES: [f32; 3] = [17.0, 15.0, 20.0];
const OUTLINE_INK: Color = rgb(0x181622);
/// Liberation Sans cap height / descent as fractions of the font size.
const CAP: f32 = 0.73;
const DESCENT: f32 = 0.21;
const BURST_GAP_MIN: f32 = 0.14;
const BURST_GAP_MAX: f32 = 0.32;
const DEFER: f32 = 0.25;
const MAX_RETRIES: u8 = 2;
const AMBIENT_MIN_M: u32 = 15;
const AMBIENT_AFTER_BURST: f32 = 2.0;
const STREAK_WINDOW: f32 = 4.0;
const PB_MIN_PRIOR_M: u32 = 100;
/// Below this height events, 250/500 and the PB share the quiet-stream budget.
const QUIET_MAX_M: u32 = 1000;
const QUIET_BUDGET: u32 = 5;
const HELLO_M: u32 = 30;
const HELLO_CHANCE: f32 = 0.80;
const HELLO_DELAY_MIN: f32 = 6.0;
const HELLO_DELAY_MAX: f32 = 14.0;
const QUIET_EVENT_CHANCE: f32 = 0.25;
const ENEMY_POP_CHANCE: f32 = 0.85;
const QUIET_M250_CHANCE: f32 = 0.50;
const QUIET_M500_CHANCE: f32 = 0.65;
const ACTIVITY_CAP_M: f32 = 5000.0;
/// Height where the below-1,000 m curve reaches 0.20, matching the linear part above.
const ACTIVITY_RAMP_M: f32 = 1000.0;
/// Floor on the below-1,000 m curve so the first hundred metres are not dead silent:
/// one ambient line per ~2.5 min before the curve overtakes it.
const ACTIVITY_QUIET_FLOOR: f32 = 0.012;
const AMBIENT_MIN_INTERVAL: f32 = 1.6;
const AMBIENT_NUM: f32 = 1.8;
/// Combo hot (docs/chat-triggers.md): from this fresh-pad combo the stream turns loud.
const COMBO_HOT_FROM: u32 = 30;
const COMBO_HOT_STEP: u32 = 10;
const COMBO_HOT_MAX: u32 = 100;
/// Step-burst sizes: two lines when the step is crossed early, three from 50 up.
const COMBO_HOT_STEP_BURST: usize = 2;
const COMBO_HOT_STEP_BURST_LATER: usize = 3;
/// Big milestones that get anticipation chat, as `(window start, milestone)` in meters.
const NEAR_MILESTONES: [(u32, u32); 4] = [(850, 1000), (2275, 2500), (4625, 5000), (7300, 7500)];
/// Lines queued on first entering a milestone's anticipation window.
const NEAR_MILESTONE_BURST: usize = 2;
/// Ambient share from `NearMilestone` inside a window; `0.4` when combo hot also applies.
const NEAR_MILESTONE_SHARE: f32 = 0.6;
const NEAR_MILESTONE_SHARE_WITH_COMBO: f32 = 0.4;
/// Anticipation cadence inside a window ramps with proximity to the milestone:
/// `NEAR_RATE_MIN` lines/s at the window edge, up to `NEAR_RATE_MAX` from
/// `NEAR_RATE_FULL_P` of the way in — at 975 m of the 850..1,000 window that is ~1.9/s.
const NEAR_RATE_MIN: f32 = 0.25;
const NEAR_RATE_MAX: f32 = 2.0;
const NEAR_RATE_FULL_P: f32 = 0.85;
/// Waiting/lurker lines only once the player has sat on the game over screen this long.
const DEATH_WAITING_AFTER: f32 = 20.0;
/// The run counts as stuck once its height has not gone up for this long.
const STUCK_AFTER: f32 = 5.0;
/// Ambient share from `Stuck` while the run is stuck.
const STUCK_SHARE: f32 = 0.6;
/// Doomed burst size (docs/chat-triggers.md "Doomed rules"): 3-4 lines, loud.
const DOOMED_BURST_MIN: i32 = 3;
const DOOMED_BURST_MAX: i32 = 4;
/// Spring chain spurts (docs/chat-triggers.md "Spring chain"): from the third spring in
/// a row, `2..=4` lines growing with the chain. `{k}` lines stop past the cache bound.
const SPRING_CHAIN_FROM: u32 = 3;
const SPRING_CHAIN_BURST_MIN: usize = 2;
const SPRING_CHAIN_BURST_MAX: usize = 4;
const SPRING_CHAIN_K_MAX: u32 = 99;
/// Combo break spurts fire for combos above this; `{k}` lines stop past the cache bound.
const COMBO_BREAK_ABOVE: u32 = 10;
const COMBO_BREAK_K_MAX: u32 = 999;
/// Quiet-stream PB spends the last reserved budget slot even after two others.
const QUIET_PB_RESERVED_AFTER: u32 = 3;
const REGULAR_ALPHA: f32 = 158.0 / 255.0;
const REGULAR_OUTLINE_ALPHA: f32 = 0.72;
/// Stream Raid pacing and the factor on every superchat roll while it runs.
const RAID_TICK_S: f32 = 0.4;
const RAID_PER_TICK: usize = 2;
const RAID_SUPERCHAT_MULT: f32 = 0.25;

/// After-death colored comments are cosmetic (no payout); in-run they are superchats.
const COLORED_ALPHA: f32 = 190.0 / 255.0;
const PREMIUM_OUTLINE_ALPHA: f32 = 0.82;
/// Superchat pill: low-opacity colored background, strong text (DESIGN §7.3.1).
const SUPERCHAT_BG_ALPHA: f32 = 0.30;
const SUPERCHAT_ALPHA: f32 = 0.90;
/// Superchat roll: `clamp(0.06 + viewers * 0.00002, 0.06, 0.40) + combo * SUPERCHAT_PER_COMBO`,
/// milestone/PB multipliers on top, capped at 0.70 (DESIGN §7.3.1). The combo term makes a
/// hot streak pay noticeably more even at low viewer counts.
const SUPERCHAT_BASE: f32 = 0.06;
const SUPERCHAT_PER_VIEWER: f32 = 0.00002;
const SUPERCHAT_CAP: f32 = 0.40;
const SUPERCHAT_ROLL_CAP: f32 = 0.70;
const SUPERCHAT_PER_COMBO: f32 = 0.004;
/// Fresh-pad combo above this forces a superchat at least every `SUPERCHAT_COMBO_GAP_S`
/// seconds while climbing (owner rule: combo > 40 pays almost every few seconds).
pub const COMBO_SUPERCHAT_FROM: u32 = 40;
pub const SUPERCHAT_COMBO_GAP_S: f32 = 3.0;
/// Milestone pools whose burst guarantees at least one paying line (owner rule: the
/// 500 m and 1,000 m milestones always drop at least one superchat, whatever the combo).
pub const MILESTONE_GUARANTEED_SUPERCHAT: [Pool; 2] = [Pool::M500, Pool::M1000];
/// Superchat amount: `rand(4..10) + floor(height_m / 500)` Money.
const SUPERCHAT_MIN: i32 = 4;
const SUPERCHAT_SPREAD: i32 = 7;
const SUPERCHAT_PER_M: u32 = 500;
/// Superchats only spawn while the run is climbing: `height_m` went up within this
/// window (owner rule: no superchat while staying in place). One second covers a whole
/// bounce cycle, so normal climbing never flickers; a stall or a fall turns it off.
const CLIMB_WINDOW_S: f32 = 1.0;
const PREMIUM_COLORS: [Color; 5] = [
    rgb(0xFACC15),
    rgb(0x38BDF8),
    rgb(0xF472B6),
    rgb(0xA3E635),
    rgb(0xFB7185),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    Ambient,
    M250,
    M500,
    M1000,
    M1500,
    M2500,
    M3000,
    M5000,
    M7500,
    NewPb,
    SpringStreak,
    PowerUp,
    EnemyPop,
    NearDeath,
    Lament,
    Encourage,
    PbDeath,
    ShortRun,
    HighRun,
    CauseFell,
    CauseEnemy,
    CauseGlass,
    /// The killing enemy was a slime; mixed with `CauseEnemy` on an enemy death.
    CauseSlime,
    /// The killing enemy was a cloud; mixed with `CauseEnemy` on an enemy death.
    CauseCloud,
    /// The doomed state was active when the run ended (docs/chat-triggers.md
    /// "Doomed rules").
    CauseDoomed,
    Waiting,
    /// Height has not gone up for `STUCK_AFTER` seconds.
    Stuck,
    /// Combo 67 surge lines (docs/chat-triggers.md): multiple SIX SEVEEEEN per burst.
    Combo67,
    /// Combo hot lines: ambient draws and step bursts while the fresh-pad combo is 30+.
    ComboHot,
    /// Anticipation lines while a run approaches a big height milestone.
    NearMilestone,
    /// Special-event announcements and the completion superchat surge (DESIGN §2.7).
    Event,
    /// Shield lost to an enemy hit (docs/chat-triggers.md "Shield lost").
    ShieldLost,
    /// Shield lost under 10 s after equipping (docs/chat-triggers.md "Shield quick loss").
    ShieldQuickLoss,
    /// The vanished one-time pad that doomed the run (docs/chat-triggers.md "Doomed rules").
    DoomedVanished,
    /// The run can no longer be saved, before the actual fall.
    Doomed,
    /// Three or more bunny springs in a row (`{k}` = chain length).
    SpringChain,
    /// A combo above 10 broke (`{k}` = the lost combo).
    ComboBreak,
    /// Superstar started (a Shield picked up while already shielded).
    Superstar,
    /// A jump that wrapped through a screen border ended on a pad.
    WrapJump,
    /// A stage transition started (`{stage}` = the new stage's name).
    NewStage,
    /// The run ended on a spike; mixed with `CauseEnemy`-style cause lines.
    CauseSpike,
    /// The killing enemy was a winged slime; mixed with `CauseEnemy`.
    CauseWingedSlime,
    /// A spike smashed by a Shield or Superstar.
    SpikeSmash,
    /// Energy drink picked up.
    EnergyDrink,
    /// Goddess Halo picked up.
    GoddessHalo,
}

const POOL_COUNT: usize = Pool::GoddessHalo as usize + 1;

/// Height milestones (meters) in climbing order.
pub const MILESTONES: [(u32, Pool); 8] = [
    (250, Pool::M250),
    (500, Pool::M500),
    (1000, Pool::M1000),
    (1500, Pool::M1500),
    (2500, Pool::M2500),
    (3000, Pool::M3000),
    (5000, Pool::M5000),
    (7500, Pool::M7500),
];

impl Pool {
    pub fn lines(self) -> &'static [&'static str] {
        match self {
            Pool::Ambient => copy::ambient(),
            Pool::M250 => copy::milestone_250(),
            Pool::M500 => copy::milestone_500(),
            Pool::M1000 => copy::milestone_1000(),
            Pool::M1500 => copy::milestone_1500(),
            Pool::M2500 => copy::milestone_2500(),
            Pool::M3000 => copy::milestone_3000(),
            Pool::M5000 => copy::milestone_5000(),
            Pool::M7500 => copy::milestone_7500(),
            Pool::NewPb => copy::new_pb(),
            Pool::SpringStreak => copy::spring_streak(),
            Pool::PowerUp => copy::power_up(),
            Pool::EnemyPop => copy::enemy_pop(),
            Pool::NearDeath => copy::near_death(),
            Pool::Lament => copy::lament(),
            Pool::Encourage => copy::encourage(),
            Pool::PbDeath => copy::pb_death(),
            Pool::ShortRun => copy::short_run(),
            Pool::HighRun => copy::high_run(),
            Pool::CauseFell => copy::cause_fell(),
            Pool::CauseEnemy => copy::cause_enemy(),
            Pool::CauseGlass => copy::cause_glass(),
            Pool::CauseSlime => copy::cause_slime(),
            Pool::CauseCloud => copy::cause_cloud(),
            Pool::CauseDoomed => copy::cause_doomed(),
            Pool::Waiting => copy::waiting(),
            Pool::Stuck => copy::stuck(),
            Pool::Combo67 => copy::combo_67(),
            Pool::ComboHot => copy::combo_hot(),
            Pool::NearMilestone => copy::near_milestone(),
            Pool::Event => copy::event(),
            Pool::ShieldLost => copy::shield_lost(),
            Pool::ShieldQuickLoss => copy::shield_quick_loss(),
            Pool::DoomedVanished => copy::doomed_vanished(),
            Pool::Doomed => copy::doomed(),
            Pool::SpringChain => copy::spring_chain(),
            Pool::ComboBreak => copy::combo_break(),
            Pool::Superstar => copy::superstar(),
            Pool::WrapJump => copy::wrap_jump(),
            Pool::NewStage => copy::new_stage(),
            Pool::CauseSpike => copy::cause_spike(),
            Pool::CauseWingedSlime => copy::cause_winged_slime(),
            Pool::SpikeSmash => copy::spike_smash(),
            Pool::EnergyDrink => copy::energy_drink(),
            Pool::GoddessHalo => copy::goddess_halo(),
        }
    }

    /// Burst ceiling for event and milestone triggers (DESIGN §7.3.2 table); the activity
    /// curve scales it down. `Pool::Ambient` and the after-death pools size themselves.
    pub fn burst_size(self) -> usize {
        match self {
            Pool::Ambient => 1,
            Pool::M250 | Pool::NearDeath | Pool::PowerUp => 4,
            Pool::M500 | Pool::M1500 => 5,
            Pool::M1000 | Pool::M2500 | Pool::M3000 | Pool::NewPb => 6,
            Pool::M5000 | Pool::M7500 => 8,
            Pool::SpringStreak | Pool::Event => 3,
            Pool::EnemyPop | Pool::WrapJump => 2,
            Pool::Combo67 => 8,
            Pool::ComboHot => COMBO_HOT_STEP_BURST_LATER,
            Pool::NearMilestone => NEAR_MILESTONE_BURST,
            Pool::ShieldLost | Pool::ShieldQuickLoss => 3,
            Pool::Superstar | Pool::EnergyDrink => 3,
            Pool::NewStage => 6,
            Pool::GoddessHalo => 4,
            Pool::SpikeSmash => 2,
            _ => 1,
        }
    }

    /// After-death colored share (cosmetic only, DESIGN §7.3.4).
    fn premium_chance(self) -> f32 {
        match self {
            Pool::NewPb | Pool::PbDeath => 0.50,
            Pool::HighRun => 0.35,
            Pool::M1000 | Pool::M2500 | Pool::M3000 | Pool::M5000 | Pool::M7500 => 0.35,
            _ => 0.18,
        }
    }

    /// In-run superchat multiplier for burst pools (DESIGN §7.3.1): milestones x2, PB x3.
    pub fn superchat_mult(self) -> f32 {
        match self {
            Pool::NewPb => 3.0,
            Pool::M1000 | Pool::M2500 | Pool::M3000 | Pool::M5000 | Pool::M7500 => 2.0,
            _ => 1.0,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Non-milestone triggers reported by the game (trigger table, DESIGN §7.3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatEvent {
    /// Bunny spring or bumper bounce; two within 4 s make a streak.
    Boost,
    PowerUp,
    EnemyPop,
    /// Pad caught near the bottom of the screen, or a Shield absorbed a hit.
    NearDeath,
    /// Shield lost to an enemy hit (docs/chat-triggers.md "Shield lost").
    ShieldLost,
    /// Shield lost under 10 s after equipping (docs/chat-triggers.md "Shield quick loss").
    ShieldQuickLoss,
    /// A jump that wrapped through a screen border ended on a pad.
    WrapJump,
}

impl ChatEvent {
    fn cooldown(self) -> f32 {
        match self {
            ChatEvent::Boost | ChatEvent::NearDeath => 8.0,
            ChatEvent::PowerUp | ChatEvent::WrapJump => 6.0,
            ChatEvent::EnemyPop => 1.5,
            ChatEvent::ShieldLost | ChatEvent::ShieldQuickLoss => 6.0,
        }
    }

    fn pool(self) -> Pool {
        match self {
            ChatEvent::Boost => Pool::SpringStreak,
            ChatEvent::PowerUp => Pool::PowerUp,
            ChatEvent::EnemyPop => Pool::EnemyPop,
            ChatEvent::NearDeath => Pool::NearDeath,
            ChatEvent::ShieldLost => Pool::ShieldLost,
            ChatEvent::ShieldQuickLoss => Pool::ShieldQuickLoss,
            ChatEvent::WrapJump => Pool::WrapJump,
        }
    }

    fn slot(self) -> usize {
        self as usize
    }
}

/// Per-pool FIFO of recently shown line indices (capacity `len / 2`), kept for the session.
#[derive(Clone, Debug)]
pub struct ChatMemory {
    recent: [VecDeque<usize>; POOL_COUNT],
}

impl Default for ChatMemory {
    fn default() -> Self {
        ChatMemory {
            recent: std::array::from_fn(|_| VecDeque::new()),
        }
    }
}

impl ChatMemory {
    fn capacity(pool: Pool) -> usize {
        pool.lines().len() / 2
    }

    pub fn recent(&self, pool: Pool) -> &VecDeque<usize> {
        &self.recent[pool.index()]
    }

    /// `n` line indices, preferring lines not in the ring; falls back to the oldest
    /// remembered lines only when the pool has fewer fresh lines than `n`. A line's
    /// `{count: N}` marker gives it N sampling slots, so high-count lines (e.g. the
    /// combo-67 SIX SEVEEEEN) may legitimately repeat within one burst.
    fn choose(&self, pool: Pool, n: usize, rng: &mut Rng) -> Vec<usize> {
        let ring = self.recent(pool);
        let mut fresh: Vec<usize> = Vec::new();
        for i in 0..pool.lines().len() {
            if ring.contains(&i) {
                continue;
            }
            let count = copy::split_attrs(pool.lines()[i]).1.count as usize;
            fresh.extend(std::iter::repeat_n(i, count));
        }
        rng.shuffle(&mut fresh);
        fresh.truncate(n);
        for &i in ring {
            if fresh.len() >= n {
                break;
            }
            fresh.push(i);
        }
        fresh
    }

    fn remember(&mut self, pool: Pool, i: usize) {
        let cap = Self::capacity(pool);
        let ring = &mut self.recent[pool.index()];
        ring.retain(|&j| j != i);
        ring.push_back(i);
        while ring.len() > cap {
            ring.pop_front();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    Regular,
    /// After-death colored comment: cosmetic only, no payout.
    Colored(Color),
    /// In-run superchat: pays `amount` Money when it spawns (DESIGN §7.3.1).
    Superchat {
        color: Color,
        amount: u32,
    },
}

#[derive(Clone, Debug)]
pub struct Comment {
    pub text: &'static str,
    /// Left edge and cap top (logical px, screen space).
    pub x: f32,
    pub y: f32,
    pub lane: usize,
    pub width: f32,
    pub speed: f32,
    pub size: f32,
    pub tint: Tint,
    /// Draw with `Fonts::kaomoji` instead of `Fonts::bold`; decided once at spawn.
    pub kaomoji: bool,
    /// Added by the CHAT frequency multiplier (never a superchat); extra comments
    /// yield their lane to a regular one.
    pub extra: bool,
}

impl Comment {
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    /// Vertical extent including descenders and outline.
    pub fn top(&self) -> f32 {
        self.y - OUTLINE
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.size * (CAP + DESCENT) + OUTLINE
    }
}

#[derive(Clone, Debug)]
struct Pending {
    /// Display text with the `{...}` attribute marker already stripped.
    text: &'static str,
    delay: f32,
    retries: u8,
    /// In-run: superchat multiplier for the viewer-scaled roll. After death: the
    /// cosmetic colored chance.
    roll: f32,
    /// Superchat decision made when the line was generated, before the frequency
    /// multiplier applies; a superchat is always shown, a non-paying line is thinned at
    /// multipliers below 1.
    pay: Pay,
    /// Retried until it spawns (a superchat is always shown at every frequency).
    must: bool,
}

/// Superchat outcome of one line, decided before the frequency multiplier applies. The
/// amount is settled here too, so a line deferred by lane congestion still pays exactly
/// what it would have paid, whatever the CHAT frequency did to the band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pay {
    /// Not a superchat.
    No,
    /// A superchat; always shown, at every frequency.
    Yes(u32),
}

/// Which RNG stream a spawn draws from: regular lines use the base stream, frequency
/// extras their own, so the setting can never shift what a run rolls.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stream {
    Main,
    Extra,
}

/// What kind of comment is asking for a lane.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Newcomer {
    Regular,
    /// A frequency extra: any regular comment in the lane blocks it.
    Extra,
    /// A superchat: frequency extras never block it. Its payout uses the hype train at
    /// spawn time, so if extras could delay it, money would depend on the CHAT setting.
    Paying,
}

/// One run's danmaku stream.
pub struct Danmaku {
    memory: ChatMemory,
    comments: Vec<Comment>,
    queue: Vec<Pending>,
    /// Extras added by the frequency multiplier: never pay, never retried, and drawn
    /// from their own RNG stream.
    extra_queue: VecDeque<Pending>,
    rng: Rng,
    /// Spawn visuals and lane choice; separate so the decision stream never depends on
    /// which (if any) lines were thinned.
    spawn_rng: Rng,
    extra_rng: Rng,
    /// CHAT frequency multiplier on regular (non-paying) comments.
    frequency: f32,
    time: f32,
    ambient_t: f32,
    next_milestone: usize,
    pb_done: bool,
    pops: u32,
    last_boost: Option<f32>,
    ready_at: [f32; 7],
    /// Quiet-stream comments spent (DESIGN §7.3.3), including the PB reserve.
    quiet_used: u32,
    hello_rolled: bool,
    /// Last height seen by `update`; event triggers fire between steps.
    height_m: u32,
    /// `time` of the last step where `height_m` increased; gates superchat spawns.
    last_rise_t: f32,
    /// The current stall already got its `Stuck` line; cleared when height goes up.
    stuck_fired: bool,
    best_m: u32,
    /// Live viewer count driving the superchat roll (DESIGN §7.3.1); set by the game.
    viewers: u32,
    /// Fresh-pad combo; raises chat activity on top of height (DESIGN §7.3.3).
    combo: u32,
    /// Highest combo step (30, 40, ...) already celebrated this streak; reset below 30.
    combo_hot_step: Option<u32>,
    /// Index into `NEAR_MILESTONES` of the next milestone still ahead this run.
    next_near: usize,
    /// The milestone whose anticipation window the run is inside, if any.
    near_window: Option<u32>,
    /// Seconds until the next proximity-ramped `NearMilestone` line; only used while
    /// `near_window` is set.
    near_t: f32,
    /// Superchats spawned in-run awaiting payout: `(amount, lane y)` per spawn.
    superchat_spawns: Vec<(u32, f32)>,
    /// Stream Raid running: extra comment ticks, lower superchat odds.
    raid: bool,
    raid_t: f32,
    /// `time` of the last superchat that actually spawned; drives the combo > 40
    /// guarantee (`COMBO_SUPERCHAT_FROM`).
    last_superchat_t: f32,
    /// The once-per-run `Doomed` burst has fired.
    doomed_fired: bool,
    /// The special event under way, for `{k}` in event lines.
    event: EventKind,
    /// The stage just entered, for `{stage}` in new-stage lines.
    stage: Stage,
    /// Comments shown in-run, superchats included (result screen stat).
    messages: u32,
    /// Set once the run ends: the screen keeps scrolling with after-death pacing.
    death: Option<DeathState>,
    bg_ambient: Vec<&'static str>,
    /// Extra ambient lines for the playing BGM (`assets/chat/bgm/<bgm_id>.md`).
    bgm_ambient: Vec<&'static str>,
}

struct DeathState {
    context: DeathContext,
    pacing: DeathPacing,
    trickle_t: f32,
    trickle_lines: u32,
    elapsed: f32,
    /// Below 1,000 m the trickle is lurkers: waiting and encouragement only.
    lurkers_only: bool,
}

impl DeathState {
    fn new(context: DeathContext, pacing: DeathPacing, trickle_t: f32) -> Self {
        DeathState {
            context,
            pacing,
            trickle_t,
            trickle_lines: 0,
            elapsed: 0.0,
            lurkers_only: context.height_m < QUIET_MAX_M,
        }
    }
}

impl Danmaku {
    pub fn new(seed: u64) -> Danmaku {
        let mut rng = Rng::new(seed);
        let ambient_t = rng.range_f32(HELLO_DELAY_MIN, HELLO_DELAY_MAX);
        Danmaku {
            memory: ChatMemory::default(),
            comments: Vec::new(),
            queue: Vec::new(),
            extra_queue: VecDeque::new(),
            rng: rng.clone(),
            spawn_rng: Rng::new(seed ^ 0x51A7_4E00),
            extra_rng: Rng::new(seed ^ 0xE17A_5C0F),
            frequency: 1.0,
            time: 0.0,
            ambient_t,
            next_milestone: 0,
            pb_done: false,
            pops: 0,
            last_boost: None,
            ready_at: [0.0; 7],
            quiet_used: 0,
            hello_rolled: false,
            height_m: 0,
            last_rise_t: 0.0,
            stuck_fired: false,
            best_m: 0,
            viewers: 12,
            combo: 0,
            combo_hot_step: None,
            next_near: 0,
            near_window: None,
            near_t: 0.0,
            superchat_spawns: Vec::new(),
            raid: false,
            raid_t: 0.0,
            last_superchat_t: 0.0,
            doomed_fired: false,
            event: EVENT_KINDS[0],
            stage: Stage::One,
            messages: 0,
            death: None,
            bg_ambient: Vec::new(),
            bgm_ambient: Vec::new(),
        }
    }

    /// Live viewer count for the superchat roll; the game calls this every step.
    pub fn set_viewers(&mut self, viewers: u32) {
        self.viewers = viewers;
    }

    /// CHAT frequency multiplier on regular (non-paying) comments. Set from the save when
    /// a run starts and again when the setting changes mid-run. A level change also
    /// changes the ambient cadence from the next interval; superchat outcomes are
    /// decided before it applies, so money is the same at every level.
    pub fn set_frequency(&mut self, multiplier: f32) {
        let m = multiplier.clamp(0.0, 2.5);
        if (m - self.frequency).abs() < 1e-4 {
            return;
        }
        self.frequency = m;
    }

    /// Fresh-pad combo for the activity curve and combo-hot chat; the game calls this
    /// every step (docs/chat-triggers.md "Combo hot").
    pub fn set_combo(&mut self, combo: u32) {
        self.combo = combo;
        if combo < COMBO_HOT_FROM {
            self.combo_hot_step = None;
            return;
        }
        let step = (combo / COMBO_HOT_STEP).min(COMBO_HOT_MAX / COMBO_HOT_STEP) * COMBO_HOT_STEP;
        let since = match self.combo_hot_step {
            Some(last) => last + COMBO_HOT_STEP,
            None => COMBO_HOT_FROM,
        };
        if step >= since && self.death.is_none() {
            self.combo_hot_step = Some(step);
            let n = if step >= 50 {
                COMBO_HOT_STEP_BURST_LATER
            } else {
                COMBO_HOT_STEP_BURST
            };
            self.burst_mixed(Pool::ComboHot, n, &[]);
        }
    }

    /// `--screen-shot play_demo`: pretend the run already passed every milestone, so
    /// teleporting to the demo height does not fire them all in one step.
    pub fn shot_skip_milestones(&mut self) {
        self.next_milestone = MILESTONES.len();
    }

    /// Debug runs starting high (`--height`): milestones below `height_m` are behind.
    pub fn skip_milestones_below(&mut self, height_m: u32) {
        self.next_milestone = MILESTONES
            .iter()
            .position(|&(m, _)| m > height_m)
            .unwrap_or(MILESTONES.len());
    }

    /// Share of ambient lines that come from `NearMilestone` inside an anticipation
    /// window; a hot combo splits it with `ComboHot` (docs/chat-triggers.md).
    fn near_milestone_share(&self) -> f32 {
        if self.combo >= COMBO_HOT_FROM {
            NEAR_MILESTONE_SHARE_WITH_COMBO
        } else {
            NEAR_MILESTONE_SHARE
        }
    }

    /// Share of ambient lines that come from `ComboHot` while the combo is hot.
    fn combo_hot_share(&self) -> f32 {
        if self.combo < COMBO_HOT_FROM {
            return 0.0;
        }
        let span = (COMBO_HOT_MAX - COMBO_HOT_FROM) as f32;
        let t = ((self.combo - COMBO_HOT_FROM) as f32 / span).clamp(0.0, 1.0);
        0.45 + 0.4 * t
    }

    /// Track big-milestone anticipation windows: entering one queues its opener burst
    /// and arms the proximity-ramped cadence.
    fn update_near_window(&mut self, height_m: u32) {
        while let Some(&(start, at)) = NEAR_MILESTONES.get(self.next_near) {
            if height_m < at {
                if height_m >= start && self.near_window != Some(at) {
                    self.near_window = Some(at);
                    self.near_t = self.near_interval(at, height_m);
                    self.burst_mixed(Pool::NearMilestone, NEAR_MILESTONE_BURST, &[]);
                }
                break;
            }
            self.next_near += 1;
            if self.near_window == Some(at) {
                self.near_window = None;
            }
        }
    }

    /// Chat activity actually used for volume: height curve plus the combo bonus,
    /// capped at 1.0 (DESIGN §7.3.3).
    fn activity_total(&self) -> f32 {
        (activity(self.height_m) + combo_bonus(self.combo)).min(1.0)
    }

    /// The run is climbing: `height_m` went up within the last `CLIMB_WINDOW_S` seconds.
    /// In-run superchats only spawn while climbing (owner rule: no superchat while
    /// staying in place, i.e. height not going up).
    fn climbing(&self) -> bool {
        self.time - self.last_rise_t <= CLIMB_WINDOW_S
    }

    fn stuck(&self) -> bool {
        self.height_m >= AMBIENT_MIN_M && self.time - self.last_rise_t >= STUCK_AFTER
    }

    /// Drain superchats spawned since the last call: `(amount, screen y)` per payout.
    pub fn take_superchat_spawns(&mut self) -> Vec<(u32, f32)> {
        std::mem::take(&mut self.superchat_spawns)
    }

    /// Comments shown in-run so far, superchats included (game-over stat).
    pub fn message_count(&self) -> u32 {
        self.messages
    }

    /// Add the equipped background's two ambient lines to the ambient pool (DESIGN-BACKGROUNDS §6).
    pub fn set_background(&mut self, bg_id: &str) {
        self.bg_ambient = crate::content::copy::background_chat(bg_id).to_vec();
    }

    /// Add the playing BGM's ambient lines when it has an `assets/chat/bgm/<bgm_id>.md`
    /// (docs/chat-triggers.md "Per-BGM ambient").
    pub fn set_bgm(&mut self, bgm_id: &str) {
        self.bgm_ambient = copy::bgm_chat(bgm_id).to_vec();
    }

    pub fn set_memory(&mut self, memory: ChatMemory) {
        self.memory = memory;
    }

    pub fn take_memory(&mut self) -> ChatMemory {
        std::mem::take(&mut self.memory)
    }

    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    /// Advance `dt` seconds: scroll, fire height/PB milestones, release queued burst
    /// comments and the ambient trickle. `prior_best_m` is the PB before this run.
    /// Once `end_run` has been called the stream keeps scrolling on the death pacing.
    pub fn update(&mut self, dt: f32, height_m: u32, prior_best_m: u32) {
        self.time += dt;
        for c in &mut self.comments {
            c.x -= c.speed * dt;
        }
        self.comments.retain(|c| c.right() >= EXIT_X);

        if height_m > self.height_m {
            self.last_rise_t = self.time;
            self.stuck_fired = false;
        }
        self.height_m = height_m;
        self.best_m = prior_best_m;
        if self.death.is_none() {
            self.update_near_window(height_m);
            if let Some(at) = self.near_window {
                self.near_tick(dt, at);
            }
            while let Some(&(at, pool)) = MILESTONES.get(self.next_milestone) {
                if height_m < at {
                    break;
                }
                self.next_milestone += 1;
                self.milestone(pool, height_m);
            }
            if !self.pb_done && prior_best_m >= PB_MIN_PRIOR_M && height_m > prior_best_m {
                self.pb_done = true;
                self.new_pb(height_m);
            }
            if !self.stuck_fired && self.stuck() {
                self.stuck_fired = true;
                self.burst_mixed(Pool::Stuck, 1, &[]);
            }
        }
        let mut queue = std::mem::take(&mut self.queue);
        queue.retain_mut(|p| {
            p.delay -= dt;
            if p.delay > 0.0 {
                return true;
            }
            if self.spawn_resolved(p.text, p.roll, p.pay, Stream::Main) {
                return false;
            }
            p.retries += 1;
            p.delay += DEFER;
            p.must || p.retries <= MAX_RETRIES
        });
        self.queue = queue;
        let mut extras = std::mem::take(&mut self.extra_queue);
        // A squeezed extra is dropped, not deferred: extras never monopolise the band.
        extras.retain_mut(|p| {
            p.delay -= dt;
            if p.delay > 0.0 {
                return true;
            }
            !self.spawn_resolved(p.text, p.roll, p.pay, Stream::Extra)
        });
        self.extra_queue = extras;

        if self.death.is_some() {
            self.death_trickle(dt);
        } else if height_m >= AMBIENT_MIN_M {
            self.ambient_tick(dt, height_m);
            if self.raid {
                self.raid_tick(dt);
            } else {
                self.combo_superchat_tick();
            }
        }
    }

    /// Owner rule: with a fresh-pad combo above `COMBO_SUPERCHAT_FROM`, a superchat must
    /// come almost every few seconds. Once the gap since the last spawned superchat
    /// passes `SUPERCHAT_COMBO_GAP_S`, force one line to pay. `decide_pay` still gates
    /// on climbing, so the guarantee never fires while the run is stalled.
    fn combo_superchat_tick(&mut self) {
        if self.combo <= COMBO_SUPERCHAT_FROM
            || self.time - self.last_superchat_t < SUPERCHAT_COMBO_GAP_S
        {
            return;
        }
        let pool = if self.combo >= COMBO_HOT_FROM {
            Pool::ComboHot
        } else {
            Pool::Ambient
        };
        // `{superchat: false}` lines never pay, even forced.
        let eligible: Vec<usize> = (0..pool.lines().len())
            .filter(|&i| copy::split_attrs(pool.lines()[i]).1.superchat != Some(false))
            .collect();
        if eligible.is_empty() {
            return;
        }
        let i = *self.rng.pick(&eligible);
        let (line, attrs) = copy::split_attrs(pool.lines()[i]);
        self.memory.remember(pool, i);
        self.try_spawn(line, attrs, 1.0, true);
    }

    /// Ambient cadence follows the activity curve at every height (docs/chat-triggers.md
    /// "Ambient"); the run's first roll is the one-time `hello` opener at `HELLO_M`.
    fn ambient_tick(&mut self, dt: f32, height_m: u32) {
        if !self.hello_rolled {
            if height_m < HELLO_M {
                return;
            }
            self.ambient_t -= dt;
            if self.ambient_t > 0.0 {
                return;
            }
            self.hello_rolled = true;
            if self.rng.chance(HELLO_CHANCE) {
                self.spawn_opener();
            }
            let a = self.activity_total();
            self.ambient_t = ambient_interval(a, &mut self.rng);
            return;
        }
        self.ambient_t -= dt;
        if self.ambient_t > 0.0 {
            return;
        }
        let a = self.activity_total();
        self.ambient_t = ambient_interval(a, &mut self.rng);
        self.ambient();
    }

    /// Quiet-stream budget check (DESIGN §7.3.3): once 3 of the 5 are spent, only a PB
    /// may use the rest.
    fn quiet_allows(&self, is_pb: bool) -> bool {
        self.quiet_used < QUIET_BUDGET && (self.quiet_used < QUIET_PB_RESERVED_AFTER || is_pb)
    }

    fn quiet_spend(&mut self) {
        self.quiet_used = (self.quiet_used + 1).min(QUIET_BUDGET);
    }

    /// Report a gameplay trigger; cooldowns and chances follow the trigger table and
    /// scale by the activity curve.
    pub fn event(&mut self, ev: ChatEvent) {
        if self.death.is_some() {
            return;
        }
        let fire = match ev {
            ChatEvent::Boost => {
                let streak = self
                    .last_boost
                    .is_some_and(|t| self.time - t <= STREAK_WINDOW);
                self.last_boost = Some(self.time);
                streak
            }
            ChatEvent::EnemyPop => {
                self.pops += 1;
                true
            }
            ChatEvent::PowerUp
            | ChatEvent::NearDeath
            | ChatEvent::ShieldLost
            | ChatEvent::ShieldQuickLoss
            | ChatEvent::WrapJump => true,
        };
        if !fire || self.time < self.ready_at[ev.slot()] {
            return;
        }
        self.ready_at[ev.slot()] = self.time + ev.cooldown();
        // The game passes the current height through `update`; events fire between
        // steps, so the curve uses the height recorded on the last step.
        let height = self.height_m;
        let pool = ev.pool();
        // Kills are the player's own doing, so they skip the quiet budget and the
        // activity roll that rate-limit passive events.
        if ev == ChatEvent::EnemyPop {
            if self.rng.chance(ENEMY_POP_CHANCE) {
                let n = scaled_burst(pool.burst_size(), self.activity_total().max(0.5));
                self.burst_mixed(pool, n, &[]);
            }
            return;
        }
        if height < QUIET_MAX_M {
            if self.rng.chance(QUIET_EVENT_CHANCE) && self.quiet_allows(false) {
                self.quiet_spend();
                self.burst_mixed(pool, 1, &[]);
            }
            return;
        }
        let a = self.activity_total();
        if self.rng.chance(0.30 + 0.70 * a) {
            let n = scaled_burst(pool.burst_size(), a);
            self.burst_mixed(pool, n, &[]);
        }
    }

    /// Bunny springs chained without touching anything else: from the third, every
    /// further spring fires a spurt (docs/chat-triggers.md "Spring chain").
    pub fn spring_chain(&mut self, chain: u32) {
        if self.death.is_some() || chain < SPRING_CHAIN_FROM {
            return;
        }
        let n = (SPRING_CHAIN_BURST_MIN + (chain - SPRING_CHAIN_FROM) as usize / 2)
            .min(SPRING_CHAIN_BURST_MAX);
        let k = (chain <= SPRING_CHAIN_K_MAX).then_some(chain);
        self.spurt(Pool::SpringChain, n, k);
    }

    /// A combo above 10 reset to 0: the bigger it was, the louder chat mourns it
    /// (docs/chat-triggers.md "Combo break"). Never on death; the death burst covers it.
    pub fn combo_break(&mut self, lost: u32) {
        if self.death.is_some() || lost <= COMBO_BREAK_ABOVE {
            return;
        }
        let n = match lost {
            ..20 => self.rng.range_i32(1, 2) as usize,
            20..50 => 3,
            50..100 => 5,
            _ => 7,
        };
        let k = (lost <= COMBO_BREAK_K_MAX).then_some(lost);
        self.spurt(Pool::ComboBreak, n, k);
    }

    /// `n` lines from `pool` with `{k}` filled in. With no `k` (a value past the cache
    /// bound) the templated lines are skipped.
    fn spurt(&mut self, pool: Pool, n: usize, k: Option<u32>) {
        let mut picks = Vec::with_capacity(n);
        for i in self.memory.choose(pool, pool.lines().len(), &mut self.rng) {
            if picks.len() >= n {
                break;
            }
            let text = match k {
                Some(k) => k_line(pool, k, i),
                None if pool.lines()[i].contains("{k}") => continue,
                None => pool.lines()[i],
            };
            self.memory.remember(pool, i);
            picks.push((pool, text, 1.0));
        }
        self.enqueue(picks, false, 0);
    }

    fn milestone(&mut self, pool: Pool, height_m: u32) {
        // The 500 m / 1,000 m bursts guarantee at least one superchat, whatever the combo.
        let min_pay = usize::from(MILESTONE_GUARANTEED_SUPERCHAT.contains(&pool));
        if height_m < QUIET_MAX_M {
            let n = milestone_size(pool, self.activity_total(), &mut self.rng);
            if n > 0 && self.quiet_allows(false) {
                self.quiet_spend();
                self.burst_mixed_pay(pool, n, &[], min_pay);
            }
            return;
        }
        let n = milestone_size(pool, self.activity_total(), &mut self.rng);
        if n > 0 {
            self.burst_mixed_pay(pool, n, &[], min_pay);
        }
    }

    fn new_pb(&mut self, height_m: u32) {
        if height_m < QUIET_MAX_M {
            let n = pb_size(height_m, self.activity_total());
            if self.quiet_allows(true) {
                self.quiet_spend();
                self.burst_mixed(Pool::NewPb, n, &[]);
            }
            return;
        }
        let n = pb_size(height_m, self.activity_total());
        self.burst_mixed(Pool::NewPb, n, &[]);
    }

    /// Queue `n` distinct lines from `pool`, interlaced with `extras` (cycles of the same
    /// pools so it can fill a large death burst). Staggers like viewers reacting in waves.
    fn burst_mixed(&mut self, pool: Pool, n: usize, extras: &[Pool]) {
        self.burst_mixed_pay(pool, n, extras, 0);
    }

    /// [`burst_mixed`] with `min_pay`: at least that many lines of the burst pay no
    /// matter the roll (milestone guarantee).
    fn burst_mixed_pay(&mut self, pool: Pool, n: usize, extras: &[Pool], min_pay: usize) {
        if n == 0 {
            return;
        }
        let mut picks: Vec<(Pool, &'static str, f32)> = Vec::new();
        let mut queues: Vec<(Pool, Vec<usize>)> = Vec::new();
        let mut all = Vec::with_capacity(1 + extras.len());
        all.push(pool);
        all.extend_from_slice(extras);
        for &p in &all {
            queues.push((p, self.memory.choose(p, n, &mut self.rng)));
        }
        let mut k = 0;
        while picks.len() < n {
            let slot = k % queues.len();
            let (p, idx) = &mut queues[slot];
            if let Some(i) = idx.pop() {
                self.memory.remember(*p, i);
                let roll = if self.death.is_some() {
                    p.premium_chance()
                } else {
                    p.superchat_mult()
                };
                let text = match *p {
                    Pool::NearMilestone => {
                        near_line(self.near_window.unwrap_or(NEAR_MILESTONES[0].1), i)
                    }
                    Pool::Event => event_line(self.event, i),
                    Pool::NewStage => stage_line(self.stage, i),
                    _ => p.lines()[i],
                };
                picks.push((*p, text, roll));
            } else if queues.iter().all(|(_, ids)| ids.is_empty()) {
                break;
            }
            k += 1;
        }
        self.enqueue(picks, false, min_pay);
    }

    /// Queue a full trigger-table burst with no activity scaling (debug fills).
    pub fn burst_direct(&mut self, pool: Pool) {
        let n = pool.burst_size();
        self.burst_mixed(pool, n, &[]);
    }

    /// Special event started (DESIGN §2.7): a small announcement burst.
    pub fn event_burst(&mut self, kind: EventKind, n: usize) {
        self.event = kind;
        self.burst_mixed(Pool::Event, n, &[]);
    }

    /// Combo 67 surge (docs/chat-triggers.md): a loud burst of SIX SEVEEEEN lines every
    /// time the fresh-pad combo hits 67. Not chance-rolled and not limited by the
    /// quiet-stream budget, like the other loud moments.
    /// The pool's `{count: ...}` weights alone leave about one surge in three with fewer
    /// than two SIX SEVEEEEN, so the first picks are swapped for it until the minimum holds.
    pub fn combo67_surge(&mut self) {
        let pool = Pool::Combo67;
        let lines = pool.lines();
        let mut ids = self.memory.choose(pool, pool.burst_size(), &mut self.rng);
        if let Some(six_seven) = lines
            .iter()
            .position(|l| copy::split_attrs(l).0 == SIX_SEVEN_LINE)
        {
            let have = ids.iter().filter(|&&i| i == six_seven).count();
            let mut missing = SIX_SEVEN_MIN.saturating_sub(have);
            for id in ids.iter_mut() {
                if missing == 0 {
                    break;
                }
                if *id != six_seven {
                    *id = six_seven;
                    missing -= 1;
                }
            }
        }
        let roll = pool.superchat_mult();
        let mut picks = Vec::with_capacity(ids.len());
        for i in ids {
            self.memory.remember(pool, i);
            picks.push((pool, lines[i], roll));
        }
        self.enqueue(picks, false, 0);
    }

    /// A stage transition started (docs/chat-triggers.md "New stage"): a loud burst
    /// naming the stage, outside the quiet budget.
    pub fn new_stage(&mut self, stage: Stage) {
        if self.death.is_some() {
            return;
        }
        self.stage = stage;
        let n = Pool::NewStage.burst_size();
        self.burst_mixed(Pool::NewStage, n, &[]);
    }

    /// A one-off loud burst from `pool` (new pickups, a smashed spike).
    pub fn loud(&mut self, pool: Pool) {
        if self.death.is_some() {
            return;
        }
        self.burst_mixed(pool, pool.burst_size(), &[]);
    }

    /// Superstar started (docs/chat-triggers.md "Superstar"): a loud burst, once per
    /// trigger. Like the other loud moments it ignores the quiet budget.
    pub fn superstar(&mut self) {
        if self.death.is_some() {
            return;
        }
        let n = Pool::Superstar.burst_size();
        self.burst_mixed(Pool::Superstar, n, &[]);
    }

    /// The run can no longer be saved (docs/chat-triggers.md "Doomed rules"): a loud
    /// 3-4 line burst, at most once per run. `vanished` says the last pad bounced on was
    /// a one-time pad that has since vanished, so the first line comes from the
    /// vanished-pad pool. It fires on an actual doomed verdict, so it never doubles as
    /// the after-death cause burst.
    pub fn doomed(&mut self, vanished: bool) {
        if self.doomed_fired || self.death.is_some() {
            return;
        }
        self.doomed_fired = true;
        let n = self.rng.range_i32(DOOMED_BURST_MIN, DOOMED_BURST_MAX) as usize;
        let mut picks: Vec<(Pool, &'static str, f32)> = Vec::with_capacity(n);
        if vanished
            && let Some(&i) = self
                .memory
                .choose(Pool::DoomedVanished, 1, &mut self.rng)
                .first()
        {
            self.memory.remember(Pool::DoomedVanished, i);
            let (line, _) = copy::split_attrs(Pool::DoomedVanished.lines()[i]);
            picks.push((Pool::DoomedVanished, line, 1.0));
        }
        for i in self.memory.choose(Pool::Doomed, n, &mut self.rng) {
            if picks.len() >= n {
                break;
            }
            self.memory.remember(Pool::Doomed, i);
            let (line, _) = copy::split_attrs(Pool::Doomed.lines()[i]);
            picks.push((Pool::Doomed, line, 1.0));
        }
        self.enqueue(picks, false, 0);
    }

    /// Special-event superchat surge (DESIGN §2.7): `n` lines, each forced to spawn as
    /// a paying superchat while the run is live.
    pub fn superchat_surge(&mut self, n: usize) {
        let ids = self.memory.choose(Pool::Event, n, &mut self.rng);
        let mut picks = Vec::with_capacity(ids.len());
        for i in ids {
            self.memory.remember(Pool::Event, i);
            picks.push((Pool::Event, event_line(self.event, i), 1.0));
        }
        self.enqueue(picks, true, 0);
    }

    /// Queue a burst. Each line's superchat outcome is decided here, before the
    /// frequency multiplier applies; non-paying lines below 1 are thinned and every
    /// non-paying line above 1 adds extras, so money never depends on the collab.
    /// `min_pay`: the first that many eligible lines pay no matter the roll — a paying
    /// line is always kept, so the guarantee holds at every frequency too.
    fn enqueue(&mut self, picks: Vec<(Pool, &'static str, f32)>, forced: bool, min_pay: usize) {
        let mut delay = 0.0;
        let mut guaranteed = 0;
        for (k, (pool, text, roll)) in picks.into_iter().enumerate() {
            if k > 0 {
                delay += self.rng.range_f32(BURST_GAP_MIN, BURST_GAP_MAX);
            }
            let (text, attrs) = copy::split_attrs(text);
            // `{superchat: false}` lines never pay, even under the guarantee.
            let eligible = attrs.superchat != Some(false);
            let force = forced || (eligible && guaranteed < min_pay);
            if force && eligible {
                guaranteed += 1;
            }
            let pay = self.decide_pay(attrs, roll, force);
            if self.keep_line(pay) {
                self.push_pending(text, delay, roll, pay);
            }
            self.push_extras(pool, delay);
        }
        self.ambient_t = self.ambient_t.max(delay + AMBIENT_AFTER_BURST);
    }

    fn push_pending(&mut self, text: &'static str, delay: f32, roll: f32, pay: Pay) {
        self.queue.push(Pending {
            text,
            delay,
            retries: 0,
            roll,
            pay,
            must: pay != Pay::No,
        });
    }

    /// A frequency extra: own queue (never retried), never pays.
    fn push_extra(&mut self, text: &'static str, delay: f32) {
        self.extra_queue.push_back(Pending {
            text,
            delay,
            retries: 0,
            roll: 1.0,
            pay: Pay::No,
            must: false,
        });
    }

    /// Superchat outcome of one line: the viewer-scaled roll, the line's `superchat`
    /// attribute and forced surges, exactly as before. Thinning and extras only ever
    /// touch `Pay::No` lines, so money never depends on the CHAT frequency.
    fn decide_pay(&mut self, attrs: copy::LineAttrs, roll: f32, forced: bool) -> Pay {
        if self.death.is_some() || !self.climbing() {
            return Pay::No;
        }
        let pays = match attrs.superchat {
            // `{superchat: false}` never pays, even in a forced surge;
            // `{superchat: true}` always pays, no roll needed.
            Some(false) => false,
            Some(true) => true,
            None => forced || self.rng.chance(self.superchat_roll(roll)),
        };
        if !pays {
            return Pay::No;
        }
        let amount = (SUPERCHAT_MIN + self.rng.range_i32(0, SUPERCHAT_SPREAD)) as u32
            + self.height_m / SUPERCHAT_PER_M;
        Pay::Yes(amount)
    }

    /// Thinning at multipliers below 1: a non-paying line is kept with probability
    /// equal to the multiplier. Drawn from `extra_rng`, so the decision stream that sets
    /// superchat money is untouched.
    fn keep_line(&mut self, pay: Pay) -> bool {
        if pay != Pay::No || self.frequency >= 1.0 {
            return true;
        }
        self.extra_rng.chance(self.frequency)
    }

    /// Extras at multipliers above 1: a non-paying line for each whole multiple of the
    /// multiplier and a fractional chance for the remainder, drawn from the same pool.
    /// Their own RNG stream keeps the main one identical to the Normal level, and they
    /// never roll a superchat.
    fn push_extras(&mut self, pool: Pool, delay: f32) {
        let mean = (self.frequency - 1.0).max(0.0);
        let whole = mean.floor() as usize;
        if pool.lines().is_empty() {
            return;
        }
        let n = whole + usize::from(self.extra_rng.chance(mean - whole as f32));
        if n == 0 {
            return;
        }
        for k in 0..n {
            let len = pool.lines().len();
            let i = ((self.extra_rng.next_f32() * len as f32) as usize).min(len - 1);
            let text = match pool {
                Pool::NearMilestone => {
                    near_line(self.near_window.unwrap_or(NEAR_MILESTONES[0].1), i)
                }
                Pool::Event => event_line(self.event, i),
                Pool::NewStage => stage_line(self.stage, i),
                _ => pool.lines()[i],
            };
            let (text, _) = copy::split_attrs(text);
            let gap = self.extra_rng.range_f32(BURST_GAP_MIN, BURST_GAP_MAX);
            self.push_extra(text, delay + gap * (k + 1) as f32);
        }
    }

    /// One ambient line: anticipation while a big milestone is in reach, combo-hot while
    /// the streak is hot (the two split the share inside a window), else the ambient pool.
    fn ambient(&mut self) {
        let mut roll = self.rng.next_f32();
        if self.stuck() {
            if roll < STUCK_SHARE {
                self.pool_ambient(Pool::Stuck);
                return;
            }
            roll = (roll - STUCK_SHARE) / (1.0 - STUCK_SHARE);
        }
        if let Some(at) = self.near_window {
            let share = self.near_milestone_share();
            if roll < share {
                self.near_ambient(at);
                return;
            }
            roll = (roll - share) / (1.0 - share);
        }
        let hot = self.combo_hot_share();
        if roll < hot {
            self.pool_ambient(Pool::ComboHot);
            return;
        }
        self.ambient_regular();
    }

    fn pool_ambient(&mut self, pool: Pool) {
        let Some(&i) = self.memory.choose(pool, 1, &mut self.rng).first() else {
            return;
        };
        let (line, attrs) = copy::split_attrs(pool.lines()[i]);
        self.ambient_line(line, attrs, pool, i);
    }

    /// Spawn one ambient line, applying the frequency multiplier: a superchat is always
    /// shown, a non-paying line is thinned below 1 and topped up above 1.
    fn ambient_line(&mut self, line: &'static str, attrs: copy::LineAttrs, pool: Pool, i: usize) {
        let pay = self.decide_pay(attrs, 1.0, false);
        // Remembered at generation, not on spawn: which lines a run draws must not
        // depend on how many of them the CHAT frequency lets onto the screen.
        self.memory.remember(pool, i);
        if !self.keep_line(pay) {
            self.push_extras(pool, 0.0);
            return;
        }
        if !self.spawn_resolved(line, 1.0, pay, Stream::Main) && pay != Pay::No {
            self.push_pending(line, 0.0, 1.0, pay);
        }
        self.push_extras(pool, 0.0);
    }

    /// Proximity-ramped anticipation cadence: the closer the run gets to the milestone,
    /// the shorter the interval between `NearMilestone` lines (docs/chat-triggers.md
    /// "Nearing milestone rules"). Ignores the quiet budget like the entry burst; the
    /// lane guard still applies, and the CHAT frequency thins these like any line.
    fn near_tick(&mut self, dt: f32, at: u32) {
        self.near_t -= dt;
        if self.near_t > 0.0 {
            return;
        }
        self.near_t = self.near_interval(at, self.height_m);
        self.near_ambient(at);
    }

    /// Seconds until the next `NearMilestone` line at `height_m`, jittered like the
    /// ambient interval: `1 / near_rate(proximity)` across the window.
    fn near_interval(&mut self, at: u32, height_m: u32) -> f32 {
        let start = NEAR_MILESTONES
            .iter()
            .find_map(|&(s, m)| (m == at).then_some(s))
            .unwrap_or(at);
        let span = (at - start).max(1) as f32;
        let p = ((height_m.saturating_sub(start)) as f32 / span).clamp(0.0, 1.0);
        (1.0 / near_rate(p)) * self.rng.range_f32(0.75, 1.25)
    }

    /// A `NearMilestone` ambient line with `{k}` filled in for `at`.
    fn near_ambient(&mut self, at: u32) {
        let Some(&i) = self
            .memory
            .choose(Pool::NearMilestone, 1, &mut self.rng)
            .first()
        else {
            return;
        };
        let (line, attrs) = copy::split_attrs(near_line(at, i));
        self.ambient_line(line, attrs, Pool::NearMilestone, i);
    }

    /// The ambient pool plus the equipped background's and the playing BGM's extra
    /// lines, one weighted draw at random (DESIGN-BACKGROUNDS §6, docs/chat-triggers.md
    /// "Per-BGM ambient").
    fn ambient_regular(&mut self) {
        let pool = Pool::Ambient;
        let base = pool.lines().len();
        let bg_n = self.bg_ambient.len();
        let total = base + bg_n + self.bgm_ambient.len();
        if total == 0 {
            return;
        }
        let ring = self.memory.recent(pool);
        let mut fresh: Vec<usize> = Vec::new();
        for i in 0..total {
            if ring.contains(&i) {
                continue;
            }
            let count = if i < base {
                copy::split_attrs(pool.lines()[i]).1.count as usize
            } else {
                1
            };
            fresh.extend(std::iter::repeat_n(i, count));
        }
        self.rng.shuffle(&mut fresh);
        if fresh.is_empty() {
            fresh.extend(ring.iter().copied());
        }
        let i = fresh[0];
        let line = if i < base {
            pool.lines()[i]
        } else {
            let j = i - base;
            if j < bg_n {
                self.bg_ambient[j]
            } else {
                self.bgm_ambient[j - bg_n]
            }
        };
        let (line, attrs) = copy::split_attrs(line);
        self.ambient_line(line, attrs, pool, i);
    }

    /// The run's one greeting roll (DESIGN §7.3.3 opener set).
    fn spawn_opener(&mut self) {
        let (line, attrs) = copy::split_attrs(self.rng.pick(copy::opener()));
        let pay = self.decide_pay(attrs, 1.0, false);
        if self.keep_line(pay) {
            self.spawn_resolved(line, 1.0, pay, Stream::Main);
        }
    }

    /// Stop the run: queue the death burst and hand the stream over to after-death
    /// pacing (DESIGN §7.3.4-5).
    pub fn end_run(&mut self, context: DeathContext) {
        let pacing = death_pacing(context.height_m, &mut self.rng);
        self.death = Some(DeathState::new(context, pacing, 0.0));
        let n = death_burst_size(context.peak_viewers);
        let pools = self.death_burst_pools(context, n);
        let mut fresh: Vec<(Pool, Vec<usize>)> = Vec::new();
        let mut entries: Vec<(Pool, &'static str, f32)> = Vec::with_capacity(n);
        for p in pools {
            if !fresh.iter().any(|(q, _)| *q == p) {
                let ids = self.memory.choose(p, n, &mut self.rng);
                fresh.push((p, ids));
            }
            let Some((_, ids)) = fresh.iter_mut().find(|(q, _)| *q == p) else {
                continue;
            };
            // A big burst can use up a pool; only then do its lines come round again.
            if ids.is_empty() {
                *ids = self.memory.choose(p, n, &mut self.rng);
            }
            let Some(i) = ids.pop() else {
                continue;
            };
            self.memory.remember(p, i);
            entries.push((p, p.lines()[i], p.premium_chance()));
        }
        self.enqueue(entries, false, 0);
        if let Some(d) = &mut self.death {
            d.trickle_t = pacing.interval_min + self.rng.range_f32(0.0, 0.5);
        }
    }

    /// Death burst mix (docs/chat-triggers.md "After death"): half the lines name the
    /// cause, interleaved with the rest (PB lines, short/high run, then lament and
    /// encouragement). A PB leads with a PB line; otherwise the cause goes first.
    /// An enemy death alternates the generic enemy lines with the killer's own file.
    fn death_burst_pools(&mut self, ctx: DeathContext, n: usize) -> Vec<Pool> {
        let cause = match ctx.cause {
            super::DeathCause::Glass => Pool::CauseGlass,
            super::DeathCause::Enemy => Pool::CauseEnemy,
            super::DeathCause::Doomed => Pool::CauseDoomed,
            super::DeathCause::Fell => Pool::CauseFell,
            super::DeathCause::Spike => Pool::CauseSpike,
        };
        let n_cause = n.div_ceil(2);
        let n_other = n - n_cause;
        let mut others = Vec::with_capacity(n_other);
        if ctx.pb {
            others.extend([Pool::PbDeath; 2]);
        }
        if ctx.short {
            others.push(Pool::ShortRun);
        } else if ctx.high {
            others.push(Pool::HighRun);
        }
        for k in 0..n_other.saturating_sub(others.len()) {
            others.push(if k % 2 == 0 {
                Pool::Lament
            } else {
                Pool::Encourage
            });
        }
        others.truncate(n_other);
        let causes: Vec<Pool> = match (ctx.cause, ctx.killer) {
            (super::DeathCause::Enemy, Some(kind)) => {
                let specific = cause_specific_pool(kind);
                (0..n_cause)
                    .map(|i| if i % 2 == 0 { cause } else { specific })
                    .collect()
            }
            _ => vec![cause; n_cause],
        };
        let mut causes = causes.into_iter();
        let mut others = others.into_iter();
        (0..n)
            .filter_map(|k| {
                if (k % 2 == 0) != ctx.pb {
                    causes.next().or_else(|| others.next())
                } else {
                    others.next().or_else(|| causes.next())
                }
            })
            .collect()
    }

    /// Trickle lines keep coming while the screen is up; the gap grows by `taper` each
    /// line but never past `ceiling` (DESIGN §7.3.4 pacing table).
    fn death_trickle(&mut self, dt: f32) {
        let Some(d) = &mut self.death else {
            return;
        };
        d.elapsed += dt;
        d.trickle_t -= dt;
        if d.trickle_t > 0.0 {
            return;
        }
        let pool = trickle_pool(d, &mut self.rng);
        let premium = pool.premium_chance();
        d.trickle_lines += 1;
        let base = self
            .rng
            .range_f32(d.pacing.interval_min, d.pacing.interval_max);
        let grown = d.pacing.interval_min * d.pacing.taper.powi(d.trickle_lines as i32);
        d.trickle_t = base.max(grown).min(d.pacing.ceiling);
        let Some(&i) = self.memory.choose(pool, 1, &mut self.rng).first() else {
            return;
        };
        let (line, attrs) = copy::split_attrs(pool.lines()[i]);
        if self.try_spawn(line, attrs, premium, false) {
            self.memory.remember(pool, i);
        }
        self.push_extras(pool, 0.0);
    }

    /// `RUN IT BACK`: clear the screen and resume normal in-run pacing.
    pub fn clear(&mut self) {
        self.comments.clear();
        self.queue.clear();
        self.extra_queue.clear();
        self.death = None;
    }

    /// Drop only the on-screen comments, keeping the pending queue (test helper).
    #[cfg(test)]
    pub fn clear_comments(&mut self) {
        self.comments.clear();
    }

    /// Lines queued but not spawned yet (test helper).
    #[cfg(test)]
    pub fn pending_lines(&self) -> Vec<&'static str> {
        self.queue.iter().map(|p| p.text).collect()
    }

    fn lane_free(&self, lane: usize, speed: f32, newcomer: Newcomer) -> bool {
        self.comments
            .iter()
            .filter(|c| c.lane == lane && !(newcomer == Newcomer::Paying && c.extra))
            .all(|c| {
                if newcomer == Newcomer::Extra && !c.extra {
                    return false;
                }
                let right = c.right();
                if right + GAP >= ENTRY_X {
                    return false;
                }
                if speed <= c.speed {
                    return true;
                }
                // `c` must leave the screen before the newcomer closes the gap.
                let exit_time = (right - EXIT_X) / c.speed;
                let catch_time = (ENTRY_X - right - GAP) / (speed - c.speed);
                exit_time <= catch_time
            })
    }

    /// DESIGN §7.3.1 superchat roll: base chance from the live viewer count plus the
    /// combo term, times the burst multiplier (`mult`), capped at `SUPERCHAT_ROLL_CAP`.
    fn superchat_roll(&self, mult: f32) -> f32 {
        let mult = if self.raid {
            mult * RAID_SUPERCHAT_MULT
        } else {
            mult
        };
        superchat_roll(self.viewers, self.combo, mult)
    }

    /// Stream Raid on or off (set by the game from the running event).
    pub fn set_raid(&mut self, on: bool) {
        if on && !self.raid {
            self.raid_t = 0.0;
        }
        self.raid = on;
    }

    /// A raid adds `RAID_PER_TICK` ambient lines every `RAID_TICK_S` on top of the
    /// regular cadence; each still rolls its superchat at the lowered raid odds.
    fn raid_tick(&mut self, dt: f32) {
        self.raid_t -= dt;
        while self.raid_t <= 0.0 {
            self.raid_t += RAID_TICK_S;
            for _ in 0..RAID_PER_TICK {
                self.ambient();
            }
        }
    }

    /// Resolve a line's superchat outcome, thin it if it does not pay, then spawn it.
    /// Generation paths decide earlier so a `Pending` keeps its outcome across retries;
    /// this wrapper is for one-shot spawns and tests.
    fn try_spawn(
        &mut self,
        text: &'static str,
        attrs: copy::LineAttrs,
        roll: f32,
        forced: bool,
    ) -> bool {
        let pay = self.decide_pay(attrs, roll, forced);
        if !self.keep_line(pay) {
            return false;
        }
        self.spawn_resolved(text, roll, pay, Stream::Main)
    }

    /// Spawn one comment. `pay` was decided when the line was generated (before the
    /// frequency multiplier); `stream` picks the RNG for visuals and the lane, so the
    /// decision stream sees the same draws whatever the level.
    fn spawn_resolved(&mut self, text: &'static str, roll: f32, pay: Pay, stream: Stream) -> bool {
        let newcomer = match (stream, pay) {
            (Stream::Extra, _) => Newcomer::Extra,
            (Stream::Main, Pay::Yes(_)) if self.death.is_none() => Newcomer::Paying,
            (Stream::Main, _) => Newcomer::Regular,
        };
        let active = if newcomer == Newcomer::Paying {
            self.comments.iter().filter(|c| !c.extra).count()
        } else {
            self.comments.len()
        };
        if active >= MAX_ACTIVE {
            return false;
        }
        let rng = match stream {
            Stream::Main => &mut self.spawn_rng,
            Stream::Extra => &mut self.extra_rng,
        };
        let r = rng.next_f32();
        let size = if r < 0.75 {
            COMMENT_SIZES[0]
        } else if r < 0.90 {
            COMMENT_SIZES[1]
        } else {
            COMMENT_SIZES[2]
        };
        let width = text_width(text, size);
        let dur = rng.range_f32(DUR_MIN, DUR_MAX);
        let speed = (ENTRY_X - EXIT_X + width) / dur;
        let mut lanes: [usize; LANES] = std::array::from_fn(|i| i);
        rng.shuffle(&mut lanes);
        let extra = stream == Stream::Extra;
        let lanes: Vec<usize> = lanes
            .into_iter()
            .filter(|&l| self.lane_free(l, speed, newcomer))
            .collect();
        let Some(&lane) = lanes.first() else {
            return false;
        };
        let rng = match stream {
            Stream::Main => &mut self.spawn_rng,
            Stream::Extra => &mut self.extra_rng,
        };
        let jitter = rng.range_f32(-LANE_JITTER, LANE_JITTER);
        let lo = BAND_TOP + OUTLINE;
        let hi = BAND_BOTTOM - size * (CAP + DESCENT) - OUTLINE;
        let y = (BAND_TOP + lane as f32 * LANE_H + jitter).clamp(lo, hi);
        let (tint, width) = if self.death.is_some() {
            // After death, colored comments are cosmetic only: no roll for payout, no sound.
            if rng.chance(roll) {
                (Tint::Colored(*rng.pick(&PREMIUM_COLORS)), width)
            } else {
                (Tint::Regular, width)
            }
        } else if let Pay::Yes(amount) = pay {
            let color = *rng.pick(&PREMIUM_COLORS);
            self.superchat_spawns.push((amount, y));
            self.last_superchat_t = self.time;
            let suffix = format!(" +{}{amount}", render::COIN);
            (
                Tint::Superchat { color, amount },
                width + text_width(&suffix, size),
            )
        } else {
            (Tint::Regular, width)
        };
        self.comments.push(Comment {
            text,
            x: ENTRY_X,
            y,
            lane,
            width,
            speed,
            size,
            tint,
            kaomoji: needs_kaomoji_font(text),
            extra,
        });
        // After-death comments are cosmetic and don't count toward the run stat.
        if self.death.is_none() {
            self.messages += 1;
        }
        true
    }
}

/// The killer's enemy-name file (`cause_slime.md` / `cause_cloud.md`), mixed with
/// `Pool::CauseEnemy` on an enemy death.
fn cause_specific_pool(kind: EnemyKind) -> Pool {
    match kind {
        EnemyKind::Slime => Pool::CauseSlime,
        EnemyKind::Cloud => Pool::CauseCloud,
        EnemyKind::WingedSlime => Pool::CauseWingedSlime,
    }
}

/// The cause pool for an after-death trickle draw: an enemy death half the time names
/// the killer instead of staying on the generic enemy lines.
fn cause_trickle_pool(ctx: &DeathContext, rng: &mut Rng) -> Pool {
    if ctx.cause == super::DeathCause::Enemy
        && let Some(kind) = ctx.killer
        && rng.chance(0.5)
    {
        return cause_specific_pool(kind);
    }
    ctx.cause.pool()
}

/// Trickle mix from DESIGN §7.3.4: the first 10 s leans on encouragement, later on
/// lurkers; a PB swaps half the early encouragement draws for PB lines.
fn trickle_pool(d: &mut DeathState, rng: &mut Rng) -> Pool {
    // Lurkers asking whether the stream is still alive only make sense once the player
    // has actually been sitting on the game over screen for a while.
    let early = d.elapsed < DEATH_WAITING_AFTER;
    if d.lurkers_only {
        return if !early && rng.chance(0.55) {
            Pool::Waiting
        } else {
            Pool::Encourage
        };
    }
    let r = rng.next_f32();
    let mut pool = if early {
        // The Waiting share is held back, so the remaining 50/30 split (DESIGN §7.3.4)
        // is renormalized to 62.5% encouragement, then lament or the cause pool.
        if r < 0.625 {
            Pool::Encourage
        } else if rng.chance(0.5) {
            Pool::Lament
        } else {
            cause_trickle_pool(&d.context, rng)
        }
    } else if r < 0.55 {
        Pool::Waiting
    } else {
        Pool::Encourage
    };
    if early && d.context.pb && pool == Pool::Encourage && rng.chance(0.5) {
        pool = Pool::PbDeath;
    }
    pool
}

/// DESIGN §7.3.1 superchat roll for `viewers` and a fresh-pad `combo` at burst
/// multiplier `mult`: the viewer-scaled base plus the combo term, times `mult`,
/// capped at `SUPERCHAT_ROLL_CAP`.
pub fn superchat_roll(viewers: u32, combo: u32, mult: f32) -> f32 {
    let base = (SUPERCHAT_BASE + viewers as f32 * SUPERCHAT_PER_VIEWER)
        .clamp(SUPERCHAT_BASE, SUPERCHAT_CAP)
        + combo as f32 * SUPERCHAT_PER_COMBO;
    (base * mult).min(SUPERCHAT_ROLL_CAP)
}

/// Superchat payout range at `height_m` (DESIGN §7.3.1): `rand(4..=11) + floor(height_m / 500)`.
pub fn superchat_money_range(height_m: u32) -> (u32, u32) {
    let bonus = height_m / SUPERCHAT_PER_M;
    (
        SUPERCHAT_MIN as u32 + bonus,
        (SUPERCHAT_MIN + SUPERCHAT_SPREAD) as u32 + bonus,
    )
}

/// DESIGN §7.3.3: the single curve every chat volume knob derives from. Below 1,000 m
/// it accelerates quadratically into `0.20` (with a sparse floor), so there is no surge
/// when the run crosses 1,000 m.
pub fn activity(height_m: u32) -> f32 {
    if height_m < AMBIENT_MIN_M {
        0.0
    } else if height_m < QUIET_MAX_M {
        let t = height_m as f32 / ACTIVITY_RAMP_M;
        (0.20 * t * t).max(ACTIVITY_QUIET_FLOOR)
    } else {
        (height_m as f32 / ACTIVITY_CAP_M).min(1.0)
    }
}

/// `NearMilestone` lines per second at proximity `p` across an anticipation window
/// (0 at the edge, 1 at the milestone): a quadratic ramp already at full rate from
/// `NEAR_RATE_FULL_P` on, so 975 m of the 850..1,000 window gets almost 2 lines/s.
fn near_rate(p: f32) -> f32 {
    let t = (p / NEAR_RATE_FULL_P).clamp(0.0, 1.0);
    NEAR_RATE_MIN + (NEAR_RATE_MAX - NEAR_RATE_MIN) * t * t
}

/// Short label for a big milestone, substituted for `{k}` in anticipation lines.
fn near_label(at: u32) -> &'static str {
    match at {
        1000 => "1k",
        2500 => "2.5k",
        5000 => "5k",
        7500 => "7.5k",
        _ => "",
    }
}

/// `near_milestone()[i]` with `{k}` filled in for the milestone at `at`. The
/// substituted strings are built once and leaked: they are `&'static str` like every
/// other chat line and the table is bounded by the number of big milestones.
fn near_line(at: u32, i: usize) -> &'static str {
    static TABLE: OnceLock<[Vec<&'static str>; NEAR_MILESTONES.len()]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        std::array::from_fn(|m| {
            let label = near_label(NEAR_MILESTONES[m].1);
            copy::near_milestone()
                .iter()
                .map(|line| {
                    if line.contains("{k}") {
                        Box::leak(line.replace("{k}", label).into_boxed_str())
                    } else {
                        *line
                    }
                })
                .collect()
        })
    });
    let m = NEAR_MILESTONES
        .iter()
        .position(|&(_, milestone)| milestone == at)
        .unwrap_or(0);
    table[m][i]
}

/// `new_stage()[i]` with `{stage}` filled in for `stage`'s name, built once per stage
/// and leaked like `event_line`.
fn stage_line(stage: Stage, i: usize) -> &'static str {
    static TABLE: OnceLock<[Vec<&'static str>; 3]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        [Stage::One, Stage::Two, Stage::WorldsEnd].map(|s| {
            copy::new_stage()
                .iter()
                .map(|line| {
                    if line.contains("{stage}") {
                        Box::leak(line.replace("{stage}", s.chat_name()).into_boxed_str())
                    } else {
                        *line
                    }
                })
                .collect()
        })
    });
    let s = match stage {
        Stage::One => 0,
        Stage::Two => 1,
        Stage::WorldsEnd => 2,
    };
    table[s][i]
}

/// `event()[i]` with `{k}` filled in for `kind`'s name, built once per event kind and
/// leaked like `near_line`.
fn event_line(kind: EventKind, i: usize) -> &'static str {
    static TABLE: OnceLock<[Vec<&'static str>; EVENT_KINDS.len()]> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        std::array::from_fn(|e| {
            let name = EVENT_KINDS[e].chat_name();
            copy::event()
                .iter()
                .map(|line| {
                    if line.contains("{k}") {
                        Box::leak(line.replace("{k}", name).into_boxed_str())
                    } else {
                        *line
                    }
                })
                .collect()
        })
    });
    let e = EVENT_KINDS.iter().position(|&k| k == kind).unwrap_or(0);
    table[e][i]
}

/// Combo (fresh-pad streak) feeds the same curve: each streak step adds this much
/// activity, capped, so a hot combo makes chat louder even at low height.
const COMBO_BONUS_PER: f32 = 0.01;
const COMBO_BONUS_CAP: f32 = 0.25;

fn combo_bonus(combo: u32) -> f32 {
    (combo as f32 * COMBO_BONUS_PER).min(COMBO_BONUS_CAP)
}

/// `max(1.6, 1.8 / activity)`, jittered `x0.75 .. x1.25` per interval; used at every
/// height above `AMBIENT_MIN_M`.
fn ambient_interval(activity: f32, rng: &mut Rng) -> f32 {
    let base = (AMBIENT_NUM / activity).max(AMBIENT_MIN_INTERVAL);
    base * rng.range_f32(0.75, 1.25)
}

/// `min(trigger max, max(1, round(1 + 4 * activity)))`.
fn scaled_burst(max: usize, activity: f32) -> usize {
    let n = (1.0 + 4.0 * activity).round().max(1.0) as usize;
    n.min(max).max(1)
}

/// Milestone sizes from the §7.3.3 table; quiet-mode 250/500 are chance rolls instead.
fn milestone_size(pool: Pool, activity: f32, rng: &mut Rng) -> usize {
    match pool {
        Pool::M250 => usize::from(rng.chance(QUIET_M250_CHANCE)),
        Pool::M500 => usize::from(rng.chance(QUIET_M500_CHANCE)),
        Pool::M1000 => 3,
        Pool::M1500 => 4,
        Pool::M2500 => 5,
        Pool::M3000 => 6,
        Pool::M5000 => 8,
        Pool::M7500 => 9,
        // Passed from a low height without crossing 1,000 m first is not expected; use
        // the scaled curve so the burst still respects activity.
        _ => scaled_burst(pool.burst_size(), activity),
    }
}

/// New-PB burst: `1-2` in quiet mode (2 at or above 500 m), else `clamp(round(6a), 3, 6)`
/// where `a` is the combo-aware activity.
fn pb_size(height_m: u32, a: f32) -> usize {
    if height_m < QUIET_MAX_M {
        if height_m >= 500 { 2 } else { 1 }
    } else {
        ((6.0 * a).round() as usize).clamp(3, 6)
    }
}

type KLines = HashMap<(usize, u32), Vec<&'static str>>;

/// `pool.lines()[i]` with `{k}` filled in for `k`. Each `(pool, k)` set is built once
/// and leaked; callers bound `k` (`SPRING_CHAIN_K_MAX`, `COMBO_BREAK_K_MAX`) so the
/// cache stays small.
fn k_line(pool: Pool, k: u32, i: usize) -> &'static str {
    static CACHE: OnceLock<Mutex<KLines>> = OnceLock::new();
    let line = pool.lines()[i];
    if !line.contains("{k}") {
        return line;
    }
    let mut cache = CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let lines = cache.entry((pool.index(), k)).or_insert_with(|| {
        let n = k.to_string();
        pool.lines()
            .iter()
            .map(|l| {
                if l.contains("{k}") {
                    &*Box::leak(l.replace("{k}", &n).into_boxed_str())
                } else {
                    *l
                }
            })
            .collect()
    });
    lines[i]
}

/// Death burst size by the run's peak Live Viewers, interpolated on `log10(viewers + 1)`
/// (owner targets: at least 5 at 0 viewers, ~20 at 100, ~50 at 1,000, capped at 80).
const DEATH_BURST_POINTS: [(f32, f32); 5] = [
    (0.0, 5.0),
    (2.0, 20.0),
    (3.0, 50.0),
    (4.0, 70.0),
    (5.0, 80.0),
];

fn death_burst_size(peak_viewers: u32) -> usize {
    let x = (peak_viewers as f32 + 1.0).log10();
    let last = DEATH_BURST_POINTS[DEATH_BURST_POINTS.len() - 1];
    let lines = DEATH_BURST_POINTS
        .windows(2)
        .find(|w| x <= w[1].0)
        .map_or(last.1, |w| {
            let (x0, y0) = w[0];
            let (x1, y1) = w[1];
            y0 + (y1 - y0) * ((x - x0) / (x1 - x0)).clamp(0.0, 1.0)
        });
    lines.round() as usize
}

/// One row of the after-death pacing table, interpolated by final height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeathPacing {
    pub burst: f32,
    pub interval_min: f32,
    pub interval_max: f32,
    pub taper: f32,
    pub ceiling: f32,
}

const DEATH_ROWS: [(f32, DeathPacing); 5] = [
    (
        0.0,
        DeathPacing {
            burst: 0.5,
            interval_min: 7.0,
            interval_max: 11.0,
            taper: 1.0,
            ceiling: 11.0,
        },
    ),
    (
        250.0,
        DeathPacing {
            burst: 1.0,
            interval_min: 5.0,
            interval_max: 8.0,
            taper: 1.0,
            ceiling: 8.0,
        },
    ),
    (
        1000.0,
        DeathPacing {
            burst: 3.0,
            interval_min: 2.0,
            interval_max: 3.0,
            taper: 1.06,
            ceiling: 6.0,
        },
    ),
    (
        2500.0,
        DeathPacing {
            burst: 5.0,
            interval_min: 1.2,
            interval_max: 2.0,
            taper: 1.05,
            ceiling: 4.5,
        },
    ),
    (
        5000.0,
        DeathPacing {
            burst: 8.0,
            interval_min: 0.7,
            interval_max: 1.5,
            taper: 1.04,
            ceiling: 3.5,
        },
    ),
];

/// The death burst is a chance roll below 250 m, so it is resolved once with the RNG.
pub fn death_pacing(height_m: u32, rng: &mut Rng) -> DeathPacing {
    let h = height_m as f32;
    // The `< 250` and `250-999` rows are bands; linear interpolation only starts at 1,000 m.
    let mut out = if h < 250.0 {
        DEATH_ROWS[0].1
    } else if h < 1000.0 {
        DEATH_ROWS[1].1
    } else {
        DEATH_ROWS[4].1
    };
    for pair in DEATH_ROWS.windows(2) {
        let (lo, a) = pair[0];
        let (hi, b) = pair[1];
        if lo < 1000.0 || h < lo || h > hi {
            continue;
        }
        let t = ((h - lo) / (hi - lo)).clamp(0.0, 1.0);
        let lerp = |x: f32, y: f32| x + (y - x) * t;
        out = DeathPacing {
            burst: lerp(a.burst, b.burst),
            interval_min: lerp(a.interval_min, b.interval_min),
            interval_max: lerp(a.interval_max, b.interval_max),
            taper: lerp(a.taper, b.taper),
            ceiling: lerp(a.ceiling, b.ceiling),
        };
        break;
    }
    let whole = if height_m < 250 {
        rng.chance(0.5)
    } else {
        true
    };
    out.burst = if whole {
        out.burst.round().max(1.0)
    } else {
        0.0
    };
    out
}

/// True when the line must be drawn with `Fonts::kaomoji`: it contains a char that
/// Liberation Sans lacks (anything beyond ASCII and Latin-1).
pub fn needs_kaomoji_font(s: &str) -> bool {
    s.chars().any(|c| c as u32 > 0xFF)
}

/// Advance width of `s` in Liberation Sans Bold (Arial Bold metrics, 1/1000 em) plus
/// estimates for the Noto Sans JP subset glyphs, so lanes can be planned without a
/// font handle.
pub fn text_width(s: &str, size: f32) -> f32 {
    let units: u32 = s.chars().map(glyph_units).sum();
    units as f32 / 1000.0 * size
}

fn glyph_units(c: char) -> u32 {
    if c == render::COIN {
        return 900;
    }
    match c as u32 {
        // CJK, kana and fullwidth forms.
        0x3000..=0x30FF | 0x4E00..=0x9FFF | 0xFE30..=0xFE4F | 0xFF01..=0xFF60 => 1000,
        // Halfwidth katakana.
        0xFF61..=0xFF9F => 500,
        0x2500..=0x257F => 1000,
        0x0370..=0x04FF => 600,
        u if u > 0xFF => 800,
        _ => glyph_units_latin(c),
    }
}

/// Liberation Sans Bold advance widths (1/1000 em).
fn glyph_units_latin(c: char) -> u32 {
    match c {
        ' ' | '.' | ',' | '/' | 'I' | 'i' | 'j' | 'l' => 278,
        '\'' => 238,
        '!' | '-' | '(' | ')' | ':' | 'f' | 't' => 333,
        'r' => 389,
        'z' => 500,
        '0'..='9' | 'J' | 'a' | 'c' | 'e' | 'k' | 's' | 'v' | 'x' | 'y' => 556,
        '?' | 'F' | 'L' | 'T' | 'Z' | 'b' | 'd' | 'g' | 'h' | 'n' | 'o' | 'p' | 'q' | 'u' => 611,
        'E' | 'P' | 'S' | 'V' | 'X' | 'Y' => 667,
        'G' | 'O' | 'Q' | 'w' => 778,
        'M' => 833,
        'm' => 889,
        'W' => 944,
        _ => 722,
    }
}

/// Rasterize every glyph a comment can show before the run starts: each glyph added
/// mid-run re-uploads the whole font atlas, which stalls phones during chat bursts.
pub fn warm_glyphs(fonts: &Fonts) {
    static TEXT: OnceLock<(String, String)> = OnceLock::new();
    let (latin, kaomoji) = TEXT.get_or_init(|| {
        let latin: String = (' '..='~').chain('\u{A1}'..='\u{FF}').collect();
        let kaomoji = (' '..='~')
            .chain(copy::KAOMOJI_GLYPHS.chars().filter(|c| !c.is_whitespace()))
            .collect();
        (latin, kaomoji)
    });
    for size in COMMENT_SIZES {
        render::warm_text(&fonts.bold, latin, size);
        render::warm_text(&fonts.kaomoji, kaomoji, size);
    }
}

/// Draw the stream over the background (callers keep it below gameplay entities).
pub fn draw(d: &Danmaku, fonts: &Fonts) {
    for c in &d.comments {
        let font = if c.kaomoji {
            &fonts.kaomoji
        } else {
            &fonts.bold
        };
        match c.tint {
            Tint::Regular => {
                let fill = pal::with_alpha(pal::WHITE, REGULAR_ALPHA);
                let outline = pal::with_alpha(OUTLINE_INK, stamp_alpha(REGULAR_OUTLINE_ALPHA));
                render::draw_text(
                    font,
                    c.text,
                    c.size,
                    v2(c.x, c.y),
                    fill,
                    Align::Left,
                    Some((outline, OUTLINE)),
                );
            }
            Tint::Colored(col) => {
                let fill = pal::with_alpha(col, COLORED_ALPHA);
                let outline = pal::with_alpha(OUTLINE_INK, stamp_alpha(PREMIUM_OUTLINE_ALPHA));
                render::draw_text(
                    font,
                    c.text,
                    c.size,
                    v2(c.x, c.y),
                    fill,
                    Align::Left,
                    Some((outline, OUTLINE)),
                );
            }
            Tint::Superchat { color, amount } => {
                // Low-opacity colored pill behind the text, amount appended (DESIGN §7.3.1).
                let pill = Rect::new(
                    c.x - 6.0,
                    c.top() - 2.0,
                    c.width + 12.0,
                    c.bottom() - c.top() + 4.0,
                );
                render::pill(pill, pal::with_alpha(color, SUPERCHAT_BG_ALPHA), None);
                let fill = pal::with_alpha(color, SUPERCHAT_ALPHA);
                let outline = pal::with_alpha(OUTLINE_INK, stamp_alpha(PREMIUM_OUTLINE_ALPHA));
                render::draw_text(
                    font,
                    c.text,
                    c.size,
                    v2(c.x, c.y),
                    fill,
                    Align::Left,
                    Some((outline, OUTLINE)),
                );
                // The amount suffix is a coin and ASCII digits, so it keeps the bold font.
                render::draw_text(
                    &fonts.bold,
                    &format!(" +{}{amount}", render::COIN),
                    c.size,
                    v2(c.x + text_width(c.text, c.size), c.y),
                    fill,
                    Align::Left,
                    Some((outline, OUTLINE)),
                );
            }
        }
    }
}

/// Per-stamp alpha so ~4 overlapping outline stamps add up to `target` on the rim.
fn stamp_alpha(target: f32) -> f32 {
    1.0 - (1.0 - target).powf(0.25)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::DeathCause;
    use crate::save::ChatFrequency;

    const DT: f32 = 1.0 / 60.0;

    fn run(d: &mut Danmaku, secs: f32, height: u32, check: &mut impl FnMut(&Danmaku)) {
        for _ in 0..(secs / DT) as usize {
            d.update(DT, height, 0);
            check(d);
        }
    }

    fn assert_no_overlap(d: &Danmaku) {
        assert!(d.comments.len() <= MAX_ACTIVE);
        for (i, a) in d.comments.iter().enumerate() {
            assert!(a.top() >= BAND_TOP && a.bottom() <= BAND_BOTTOM, "{a:?}");
            for b in &d.comments[i + 1..] {
                if a.lane == b.lane {
                    let apart = a.right() <= b.x || b.right() <= a.x;
                    assert!(apart, "overlap: {a:?} / {b:?}");
                }
            }
        }
    }

    #[test]
    fn heavy_traffic_never_overlaps_and_stays_in_band() {
        for seed in 1..6 {
            let mut d = Danmaku::new(seed);
            let mut max_seen = 0;
            for k in 0..40 {
                let pool = [Pool::M5000, Pool::NewPb, Pool::Ambient, Pool::M7500][k % 4];
                d.burst_direct(pool);
                run(&mut d, 0.7, 3000, &mut |d| {
                    assert_no_overlap(d);
                    max_seen = max_seen.max(d.comments.len());
                });
            }
            assert!(max_seen >= 8, "seed {seed}: only {max_seen} on screen");
        }
    }

    #[test]
    fn lane_rule_blocks_entry_and_catch_up() {
        let mut d = Danmaku::new(1);
        d.comments.push(Comment {
            text: "www",
            x: 300.0,
            y: 70.0,
            lane: 0,
            width: 50.0,
            speed: 120.0,
            size: 17.0,
            tint: Tint::Regular,
            kaomoji: false,
            extra: false,
        });
        assert!(d.lane_free(0, 100.0, Newcomer::Regular));
        // A much faster comment would catch the slow one before it leaves.
        assert!(!d.lane_free(0, 400.0, Newcomer::Regular));
        d.comments[0].x = 420.0;
        assert!(
            !d.lane_free(0, 100.0, Newcomer::Regular),
            "right edge not clear yet"
        );
        assert!(d.lane_free(1, 400.0, Newcomer::Regular));
        // A frequency extra never takes a lane a regular comment is scrolling in.
        assert!(!d.lane_free(0, 100.0, Newcomer::Extra));
        d.comments[0].extra = true;
        assert!(
            d.lane_free(0, 100.0, Newcomer::Paying),
            "extras never block a superchat"
        );
        assert!(!d.lane_free(0, 100.0, Newcomer::Regular));
    }

    #[test]
    fn bursts_never_repeat_a_line() {
        let mut d = Danmaku::new(9);
        for pool in [Pool::M5000, Pool::M7500, Pool::NewPb, Pool::M250] {
            for _ in 0..6 {
                d.queue.clear();
                d.burst_direct(pool);
                let texts: Vec<_> = d.queue.iter().map(|p| p.text).collect();
                assert_eq!(texts.len(), pool.burst_size());
                for (i, t) in texts.iter().enumerate() {
                    assert!(!texts[..i].contains(t), "{pool:?} repeated {t}");
                }
            }
        }
    }

    #[test]
    fn combo67_surge_queues_a_burst_with_multiple_six_seveeeen() {
        let mut d = Danmaku::new(9);
        d.combo67_surge();
        let texts: Vec<_> = d.queue.iter().map(|p| p.text).collect();
        assert_eq!(texts.len(), Pool::Combo67.burst_size());
        let six_seven = texts.iter().filter(|&&t| t == "SIX SEVEEEEN").count();
        assert!(
            six_seven >= 2,
            "surge should include multiple SIX SEVEEEEN, got {six_seven}: {texts:?}"
        );
    }

    #[test]
    fn doomed_burst_fires_once_per_run() {
        let mut d = Danmaku::new(9);
        d.update(DT, 3000, 0);
        d.queue.clear();
        d.doomed(false);
        let first = d.pending_lines();
        assert!(
            (DOOMED_BURST_MIN as usize..=DOOMED_BURST_MAX as usize).contains(&first.len()),
            "{first:?}"
        );
        assert!(first.iter().all(|l| Pool::Doomed.lines().contains(l)));
        d.doomed(false);
        assert_eq!(d.pending_lines(), first, "at most once per run");
    }

    #[test]
    fn doomed_with_a_vanished_pad_leads_with_a_vanished_line() {
        let mut d = Danmaku::new(5);
        d.update(DT, 2500, 0);
        d.queue.clear();
        d.doomed(true);
        let lines = d.pending_lines();
        assert!(
            (DOOMED_BURST_MIN as usize..=DOOMED_BURST_MAX as usize).contains(&lines.len()),
            "{lines:?}"
        );
        assert!(
            Pool::DoomedVanished.lines().contains(&lines[0]),
            "first line must be a vanished-pad line: {lines:?}"
        );
        assert!(
            lines[1..].iter().all(|l| Pool::Doomed.lines().contains(l)),
            "the rest come from the general pool: {lines:?}"
        );
    }

    #[test]
    fn doomed_does_not_fire_after_the_run_ended() {
        let mut d = Danmaku::new(3);
        d.update(DT, 1000, 0);
        d.end_run(super::DeathContext {
            height_m: 3000,
            pb: false,
            short: false,
            high: true,
            cause: DeathCause::Fell,
            killer: None,
            peak_viewers: 0,
        });
        d.queue.clear();
        d.comments.clear();
        d.doomed(false);
        assert!(
            d.pending_lines().is_empty(),
            "the death burst is not doubled"
        );
    }

    #[test]
    fn burst_cascade_is_staggered() {
        let mut d = Danmaku::new(4);
        d.burst_direct(Pool::M1000);
        let delays: Vec<f32> = d.queue.iter().map(|p| p.delay).collect();
        assert_eq!(delays[0], 0.0);
        for w in delays.windows(2) {
            let gap = w[1] - w[0];
            assert!((BURST_GAP_MIN..=BURST_GAP_MAX).contains(&gap), "{gap}");
        }
        assert!(d.ambient_t >= delays[delays.len() - 1] + AMBIENT_AFTER_BURST);
    }

    /// Spawned + still-queued comment lines.
    fn lines_in_flight(d: &Danmaku) -> Vec<&'static str> {
        let queued = d.queue.iter().map(|p| p.text);
        d.comments.iter().map(|c| c.text).chain(queued).collect()
    }

    /// A run of `secs` climbing at `mps` meters per second from `start_m`, with a typical
    /// event stream (`ChatEvent`s at `event_rate` per second); returns every line spawned
    /// or queued.
    fn climb(
        d: &mut Danmaku,
        secs: f32,
        start_m: u32,
        mps: f32,
        event_rate: f32,
        prior_best: u32,
    ) -> Vec<&'static str> {
        let mut seen: Vec<&'static str> = Vec::new();
        let mut acc = 0.0;
        let mut event_phase = 0.0;
        let steps = (secs / DT) as usize;
        for _ in 0..steps {
            acc += DT;
            let h = start_m + (acc * mps) as u32;
            d.update(DT, h, prior_best);
            event_phase += event_rate * DT;
            if event_phase >= 1.0 {
                event_phase -= 1.0;
                let ev =
                    [ChatEvent::Boost, ChatEvent::PowerUp, ChatEvent::EnemyPop][seen.len() % 3];
                d.event(ev);
            }
            for line in lines_in_flight(d) {
                if !seen.contains(&line) {
                    seen.push(line);
                }
            }
        }
        seen
    }

    #[test]
    fn activity_matches_the_design_table() {
        assert_eq!(activity(0), 0.0);
        assert_eq!(activity(14), 0.0);
        // The low-end floor keeps the first metres sparse but alive, then the curve
        // accelerates into 0.20 at 1,000 m (no cliff).
        assert!((activity(15) - ACTIVITY_QUIET_FLOOR).abs() < 1e-6);
        assert!((activity(100) - ACTIVITY_QUIET_FLOOR).abs() < 1e-6);
        assert!((activity(500) - 0.05).abs() < 1e-4);
        assert!((activity(750) - 0.1125).abs() < 1e-4);
        assert!((activity(950) - 0.1805).abs() < 1e-4);
        let mut prev = activity(15);
        for h in 16..1000 {
            let a = activity(h);
            assert!(a >= prev - 1e-6, "{h}: activity dropped");
            prev = a;
        }
        assert!((activity(1000) - 0.20).abs() < 1e-6);
        assert!((activity(1500) - 0.30).abs() < 1e-6);
        assert!((activity(2500) - 0.50).abs() < 1e-6);
        assert!((activity(3000) - 0.60).abs() < 1e-6);
        assert!((activity(4000) - 0.80).abs() < 1e-6);
        assert_eq!(activity(5000), 1.0);
        assert_eq!(activity(9000), 1.0, "capped at 1.0");

        // Ambient intervals (1.8 / a, clamped at 1.6) and the burst/chance columns.
        let mut rng = Rng::new(1);
        for (h, interval, chance) in [
            (1000, 9.0, 0.44),
            (1500, 6.0, 0.51),
            (2500, 3.6, 0.65),
            (3000, 3.0, 0.72),
            (4000, 2.25, 0.86),
            (5000, 1.8, 1.0),
        ] {
            let a = activity(h);
            let base = (AMBIENT_NUM / a).max(AMBIENT_MIN_INTERVAL);
            assert!((base - interval).abs() < 0.01, "{h}: {base} vs {interval}");
            let jittered = ambient_interval(a, &mut rng);
            assert!(
                (interval * 0.75..=interval * 1.25).contains(&jittered),
                "{h}: {jittered}"
            );
            assert!((0.30 + 0.70 * a - chance).abs() < 0.01, "{h}");
        }
        for (h, burst) in [(1000, 2), (1500, 2), (2500, 3), (3000, 3), (5000, 5)] {
            assert_eq!(scaled_burst(8, activity(h)), burst, "{h}");
        }
        for (h, burst) in [(1000, 3), (1500, 4), (2500, 5), (3000, 6), (5000, 8)] {
            assert_eq!(milestone_size(Pool::M1000, activity(h), &mut rng), 3);
            assert_eq!(milestone_size(Pool::M1000, activity(h), &mut rng), 3);
            let pool = match h {
                1000 => Pool::M1000,
                1500 => Pool::M1500,
                2500 => Pool::M2500,
                3000 => Pool::M3000,
                _ => Pool::M5000,
            };
            assert_eq!(milestone_size(pool, activity(h), &mut rng), burst, "{h}");
        }
        for (h, pb) in [
            (1000, 3),
            (1500, 3),
            (2500, 3),
            (3000, 4),
            (4000, 5),
            (5000, 6),
        ] {
            assert_eq!(pb_size(h, activity(h)), pb, "{h}");
        }
    }

    #[test]
    fn quiet_climb_spawns_at_most_five_trigger_comments() {
        // The quiet budget only covers the non-ambient triggers, so a short run cannot
        // flood: events, 250/500 and the PB together stay inside the 5-line budget
        // (enemy kills are exempt on purpose).
        let trigger_pools = [
            Pool::SpringStreak,
            Pool::PowerUp,
            Pool::NearDeath,
            Pool::M250,
            Pool::M500,
            Pool::NewPb,
        ];
        for seed in 0..200 {
            let mut d = Danmaku::new(seed);
            // 0 -> 900 m over 45 s (~20 m/s) with a spring/power-up/pop every ~1.2 s.
            let seen = climb(&mut d, 45.0, 0, 20.0, 0.85, 50);
            assert!(d.quiet_used <= QUIET_BUDGET);
            let triggers = seen
                .into_iter()
                .filter(|line| trigger_pools.iter().any(|p| p.lines().contains(line)))
                .count();
            // A PB burst can show 2 lines for one budget slot.
            assert!(
                triggers <= QUIET_BUDGET as usize + 1,
                "seed {seed}: {triggers} trigger lines"
            );
        }
    }

    #[test]
    fn comment_rate_rises_monotonically_with_height() {
        let count = |height: u32| {
            let mut best = 0;
            for seed in 0..30 {
                let mut d = Danmaku::new(seed);
                let lines = climb(&mut d, 60.0, height, 0.0, 0.6, 0);
                best = best.max(lines.len());
            }
            best
        };
        let (a, b, c, e) = (count(500), count(1000), count(2500), count(5000));
        assert!(a < b && b < c && c < e, "{a} {b} {c} {e}");
    }

    /// Ambient lines spawned over `secs` at a fixed height with no combo or events. One
    /// warm-up update fires (and is discarded with) the height's milestones so they do
    /// not count as ambient. Proximity-ramped `NearMilestone` lines are excluded too:
    /// this helper measures the ambient curve, not the anticipation surge.
    fn ambient_lines(seed: u64, secs: f32, height: u32) -> usize {
        let mut d = Danmaku::new(seed);
        d.update(DT, height, 0);
        d.comments.clear();
        d.queue.clear();
        let mut spawned = 0;
        let mut seen: Vec<&'static str> = Vec::new();
        for _ in 0..(secs / DT) as usize {
            d.update(DT, height, 0);
            for c in &d.comments {
                let is_near = [1000u32, 2500, 5000, 7500]
                    .iter()
                    .any(|&at| near_lines_for(at).iter().any(|l| l.as_str() == c.text));
                if !seen.contains(&c.text) && !is_near {
                    seen.push(c.text);
                    spawned += 1;
                }
            }
        }
        spawned
    }

    #[test]
    fn ambient_volume_accelerates_without_a_cliff_at_1000_m() {
        let per_minute = |height: u32| {
            (0..40u64)
                .map(|seed| ambient_lines(seed, 120.0, height))
                .sum::<usize>() as f32
                / 40.0
        };
        let heights = [200, 500, 750, 950, 1050];
        let counts: Vec<f32> = heights.iter().map(|&h| per_minute(h)).collect();
        for w in counts.windows(2) {
            assert!(w[0] < w[1], "{heights:?}: {counts:?}");
        }
        let (a, b) = (per_minute(950), per_minute(1050));
        assert!(
            (a - b).abs() / b.max(a) < 0.35,
            "cliff at 1,000 m: 950 -> {a}, 1050 -> {b}"
        );
    }

    #[test]
    fn bgm_ambient_lines_join_the_ambient_pool_at_random() {
        // Spawned comments carry the display text, so compare marker-stripped lines.
        let bgm_displays: Vec<&str> = copy::bgm_chat("30k")
            .iter()
            .map(|l| copy::split_attrs(l).0)
            .collect();
        let ambient_displays: Vec<&str> = copy::ambient()
            .iter()
            .map(|l| copy::split_attrs(l).0)
            .collect();
        let mut d = Danmaku::new(11);
        d.set_bgm("30k");
        assert_eq!(d.bgm_ambient.as_slice(), copy::bgm_chat("30k"));
        let mut total = 0;
        let mut bgm = 0;
        for _ in 0..600 {
            d.comments.clear();
            d.ambient();
            if let Some(c) = d.comments.first() {
                total += 1;
                if bgm_displays.contains(&c.text) {
                    bgm += 1;
                } else {
                    assert!(ambient_displays.contains(&c.text), "{}", c.text);
                }
            }
        }
        assert!(total > 0);
        assert!(bgm > 0, "no bgm line in {total} ambient draws");
        // A BGM without a chat file adds nothing.
        let mut plain = Danmaku::new(11);
        plain.set_bgm("heartbreak_5050");
        assert!(plain.bgm_ambient.is_empty());
    }

    /// `888888` is in both the ambient and combo-hot pools, so text alone cannot tell
    /// which pool an ambient line came from.
    fn is_combo_hot_only(text: &str) -> bool {
        copy::combo_hot().contains(&text) && !copy::ambient().contains(&text)
    }

    #[test]
    fn combo_hot_share_grows_with_the_combo() {
        let share = |combo: u32| {
            let mut d = Danmaku::new(1);
            d.set_combo(combo);
            d.combo_hot_share()
        };
        assert_eq!(share(0), 0.0);
        assert_eq!(share(29), 0.0);
        assert!((share(30) - 0.45).abs() < 1e-6);
        assert!((share(100) - 0.85).abs() < 1e-6);
        assert!(share(30) < share(50) && share(50) < share(100));

        // Ambient lines are drawn from ComboHot more often the higher the combo.
        let hot_share = |combo: u32| {
            let mut d = Danmaku::new(7);
            d.set_combo(combo);
            let mut hot = 0;
            let mut total = 0;
            for _ in 0..600 {
                d.comments.clear();
                d.ambient();
                let Some(c) = d.comments.first() else {
                    continue;
                };
                total += 1;
                if is_combo_hot_only(c.text) {
                    hot += 1;
                }
            }
            hot as f32 / total.max(1) as f32
        };
        assert!(hot_share(30) > 0.2, "{}", hot_share(30));
        assert!(hot_share(30) < hot_share(100));
    }

    #[test]
    fn no_combo_hot_while_the_combo_is_below_30() {
        let mut d = Danmaku::new(3);
        d.set_combo(29);
        for _ in 0..600 {
            d.comments.clear();
            d.ambient();
            if let Some(c) = d.comments.first() {
                assert!(!is_combo_hot_only(c.text), "{}", c.text);
            }
        }
        assert!(d.queue.is_empty());
    }

    #[test]
    fn combo_hot_step_bursts_fire_once_per_step_and_reset() {
        let mut d = Danmaku::new(4);
        d.set_combo(30);
        assert_eq!(d.queue.len(), 2, "first step at 30");
        d.queue.clear();
        d.set_combo(31);
        assert!(d.queue.is_empty(), "staying in the step does not re-fire");
        d.set_combo(40);
        assert_eq!(d.queue.len(), 2, "the next step");
        d.queue.clear();
        d.set_combo(50);
        assert_eq!(d.queue.len(), 3, "50+ is louder");
        assert!(d.queue.iter().all(|p| copy::combo_hot().contains(&p.text)));
        d.queue.clear();
        d.set_combo(100);
        assert_eq!(d.queue.len(), 3, "the last step");
        // A lost streak resets the tracking: back at 30 fires again.
        d.queue.clear();
        d.set_combo(0);
        d.set_combo(30);
        assert_eq!(d.queue.len(), 2, "step fires again after the streak cracks");
    }

    #[test]
    fn event_lines_name_the_running_event() {
        let raw = copy::event();
        let templated: Vec<usize> = (0..raw.len()).filter(|&i| raw[i].contains("{k}")).collect();
        assert!(!templated.is_empty(), "event.md has no {{k}} lines");
        for kind in EVENT_KINDS {
            for &i in &templated {
                let line = event_line(kind, i);
                assert!(
                    line.contains(kind.chat_name()) && !line.contains("{k}"),
                    "{line}"
                );
                // The longest event name may run a little past the usual 28-char cap.
                assert!(line.chars().count() <= 30, "too long: {line}");
            }
        }
        let mut d = Danmaku::new(7);
        d.event_burst(EventKind::MoneyRush, raw.len());
        assert!(d.queue.iter().all(|c| !c.text.contains("{k}")));
    }

    fn near_lines_for(at: u32) -> Vec<String> {
        let label = near_label(at);
        copy::near_milestone()
            .iter()
            .map(|line| line.replace("{k}", label))
            .collect()
    }

    fn near_count(d: &Danmaku, at: u32) -> usize {
        let lines = near_lines_for(at);
        d.queue
            .iter()
            .map(|p| p.text)
            .chain(d.comments.iter().map(|c| c.text))
            .filter(|text| lines.iter().any(|l| l == text))
            .count()
    }

    #[test]
    fn near_milestone_windows_fire_once_and_substitute_the_label() {
        let mut d = Danmaku::new(9);
        d.update(DT, NEAR_MILESTONES[0].0 - 1, 0);
        d.queue.clear();
        assert_eq!(d.near_window, None, "not in the window yet");
        d.update(DT, NEAR_MILESTONES[0].0, 0);
        assert_eq!(d.near_window, Some(1000));
        assert_eq!(near_count(&d, 1000), NEAR_MILESTONE_BURST, "entering");
        d.queue.clear();
        d.update(DT, NEAR_MILESTONES[0].0 + 10, 0);
        assert!(d.queue.is_empty(), "the window fires once");
        d.update(DT, 1000, 0);
        assert_eq!(d.near_window, None, "passed");
        for _ in 0..120 {
            d.update(DT, 1100, 0);
        }
        assert!(d.near_window.is_none());

        // Each big milestone gets its own window and label.
        for &(start, at) in &NEAR_MILESTONES {
            let mut d = Danmaku::new(11);
            d.update(DT, start, 0);
            assert_eq!(d.near_window, Some(at));
            assert_eq!(near_count(&d, at), NEAR_MILESTONE_BURST, "{at}");
        }
        for &(at, _) in &NEAR_MILESTONES {
            for (i, line) in near_lines_for(at).iter().enumerate() {
                assert!(
                    copy::chat_line_is_displayable(line) && !line.contains("{k}"),
                    "{line}"
                );
                let _ = i;
            }
        }
        assert_eq!(near_line(1000, 0), "1k soon...");
        assert_eq!(near_line(2500, 1), "2.5k incoming");
        assert_eq!(near_line(5000, 4), "5k 5k 5k");
        assert_eq!(near_line(7500, 2), "almost 7.5k");
        assert_eq!(near_line(7500, 6), "she can do it");
    }

    #[test]
    fn near_milestone_lines_only_appear_inside_a_window() {
        let mut d = Danmaku::new(13);
        for height in [100, 500, 830, 1200, 2000] {
            d.comments.clear();
            for _ in 0..300 {
                d.update(DT, height, 0);
                for at in [1000, 2500, 5000, 7500] {
                    let lines = near_lines_for(at);
                    assert!(
                        !d.comments.iter().any(|c| lines.iter().any(|l| l == c.text)),
                        "{height} m: {} outside its window",
                        d.comments.last().unwrap().text
                    );
                    assert!(!d.queue.iter().any(|p| lines.iter().any(|l| l == p.text)));
                }
            }
        }
        // Inside the 1,000 m window the anticipation lines do show up.
        let mut d = Danmaku::new(17);
        let lines = near_lines_for(1000);
        let mut seen = false;
        for _ in 0..3600 {
            d.update(DT, 900, 0);
            seen |= d.comments.iter().any(|c| lines.iter().any(|l| l == c.text));
        }
        assert!(seen, "no anticipation ambient line inside the window");
    }

    #[test]
    fn near_milestone_ambient_share_splits_with_combo_hot() {
        let near_lines = near_lines_for(1000);
        let shares = |combo: u32| {
            let mut d = Danmaku::new(19);
            d.near_window = Some(1000);
            d.set_combo(combo);
            let mut near = 0;
            let mut hot = 0;
            let mut total = 0;
            for _ in 0..800 {
                d.comments.clear();
                d.ambient();
                let Some(c) = d.comments.first() else {
                    continue;
                };
                total += 1;
                if near_lines.iter().any(|l| l == c.text) {
                    near += 1;
                } else if is_combo_hot_only(c.text) {
                    hot += 1;
                }
            }
            let total = total.max(1) as f32;
            (near as f32 / total, hot as f32 / total)
        };
        let (near, hot) = shares(0);
        assert!((near - NEAR_MILESTONE_SHARE).abs() < 0.15, "{near}");
        assert_eq!(hot, 0.0);

        // With a hot combo the anticipation share drops and ComboHot takes the rest.
        let (near, hot) = shares(100);
        let want = NEAR_MILESTONE_SHARE_WITH_COMBO;
        assert!((near - want).abs() < 0.15, "{near}");
        assert!((hot - (1.0 - want) * 0.85).abs() < 0.15, "{hot}");
    }

    #[test]
    fn near_milestone_cadence_ramps_with_proximity() {
        // The rate function: monotonic, a trickle at the window edge, capped at max.
        assert!((near_rate(0.0) - NEAR_RATE_MIN).abs() < 1e-6);
        let mut prev = near_rate(0.0);
        for i in 1..=100 {
            let r = near_rate(i as f32 / 100.0);
            assert!(r >= prev - 1e-6, "rate dropped at p={i}/100");
            prev = r;
        }
        assert!((near_rate(1.0) - NEAR_RATE_MAX).abs() < 1e-6);
        // At 975 m of the 850..1,000 window (p = 125/150) the cadence is almost 2 lines/s.
        let at_975 = near_rate(125.0 / 150.0);
        assert!(
            (1.8..2.0).contains(&at_975),
            "975 m should be almost 2 lines/s, got {at_975}"
        );
    }

    #[test]
    fn near_milestone_lines_surge_in_the_final_stretch() {
        let near = near_lines_for(1000);
        for seed in 0..8 {
            let mut d = Danmaku::new(seed);
            // Climb 850 -> 1,000 m at 20 m/s (~7.5 s), recording when each near line spawns.
            let mut seen: Vec<&'static str> = Vec::new();
            let mut spawned: Vec<(f32, u32)> = Vec::new();
            let mut acc = 0.0_f32;
            loop {
                acc += DT;
                let h = 850 + (acc * 20.0) as u32;
                if h >= 1000 {
                    break;
                }
                d.update(DT, h, 0);
                for c in &d.comments {
                    if !seen.contains(&c.text) && near.iter().any(|l| l == c.text) {
                        seen.push(c.text);
                        spawned.push((d.time, h));
                    }
                }
            }
            // A few lines from 900 m on, then a surge in the last 25 m (975..1,000 = 1.25 s).
            let from_900 = spawned.iter().filter(|&&(_, h)| h >= 900).count();
            assert!(
                (2..=12).contains(&from_900),
                "seed {seed}: {from_900} near lines from 900 m: {spawned:?}"
            );
            let surge = spawned.iter().filter(|&&(_, h)| h >= 975).count();
            let rate = surge as f32 / 1.25;
            assert!(
                rate >= 1.5,
                "seed {seed}: only {rate}/s in the 975-1,000 m stretch: {spawned:?}"
            );
        }
    }

    #[test]
    fn on_screen_never_exceeds_the_cap() {
        for seed in 1..20 {
            let mut d = Danmaku::new(seed);
            for _ in 0..600 {
                d.update(DT, 5000, 0);
                d.event(ChatEvent::PowerUp);
                d.event(ChatEvent::Boost);
                assert!(d.comments.len() <= MAX_ACTIVE);
            }
            assert_no_overlap(&d);
        }
    }

    #[test]
    fn milestones_and_pb_fire_once() {
        let mut d = Danmaku::new(3);
        d.update(DT, 260, 200);
        assert_eq!(d.next_milestone, 1);
        assert!(d.pb_done);
        for _ in 0..600 {
            d.update(DT, 270, 200);
        }
        assert!(d.queue.is_empty());
        let mut low = Danmaku::new(3);
        low.update(DT, 60, 50);
        assert!(!low.pb_done, "PB needs a prior best >= 100m");
        // Exactly one 250 m milestone even after lingering above it.
        let mut d = Danmaku::new(3);
        run(&mut d, 3.0, 260, &mut |_| {});
        assert_eq!(d.next_milestone, 1);
    }

    #[test]
    fn quiet_events_are_rare_and_cheap() {
        let mut fired = 0;
        for seed in 0..400 {
            let mut d = Danmaku::new(seed);
            d.update(DT, 400, 0);
            d.event(ChatEvent::PowerUp);
            if !d.queue.is_empty() {
                fired += 1;
                assert_eq!(d.queue.len(), 1, "quiet events are one line");
            }
        }
        let rate = fired as f32 / 400.0;
        assert!(rate <= 0.30, "quiet event rate {rate}");
    }

    #[test]
    fn quiet_budget_reserves_the_last_lines_for_a_pb() {
        let mut d = Danmaku::new(6);
        d.quiet_used = 3;
        d.update(DT, 300, 0);
        d.event(ChatEvent::PowerUp);
        d.update(DT, 300, 0);
        assert!(d.queue.is_empty(), "budget spent, PB not yet");
        d.pb_done = false;
        d.update(DT, 520, 300);
        let pb: Vec<_> = lines_in_flight(&d)
            .into_iter()
            .filter(|line| copy::new_pb().contains(line))
            .collect();
        assert_eq!(pb.len(), 2, "a PB at 500 m gets 2 lines: {pb:?}");
    }

    fn death_lines(cause: super::super::DeathCause) -> Vec<&'static str> {
        let mut d = Danmaku::new(5);
        d.update(DT, 3000, 0);
        d.queue.clear();
        d.end_run(DeathContext {
            height_m: 3000,
            pb: false,
            short: false,
            high: true,
            cause,
            killer: None,
            peak_viewers: 1000,
        });
        d.queue.iter().map(|p| p.text).collect()
    }

    #[test]
    fn glass_lines_only_come_with_a_glass_death() {
        let glass = death_lines(super::super::DeathCause::Glass);
        assert!(glass.iter().any(|t| copy::cause_glass().contains(t)));
        let fell = death_lines(super::super::DeathCause::Fell);
        assert!(!fell.iter().any(|t| copy::cause_glass().contains(t)));
    }

    #[test]
    fn doomed_lines_only_come_with_a_doomed_death() {
        let doomed = death_lines(super::super::DeathCause::Doomed);
        assert!(doomed.iter().any(|t| copy::cause_doomed().contains(t)));
        let fell = death_lines(super::super::DeathCause::Fell);
        assert!(!fell.iter().any(|t| copy::cause_doomed().contains(t)));
    }

    fn queued(d: &Danmaku) -> Vec<&'static str> {
        d.queue.iter().map(|p| p.text).collect()
    }

    #[test]
    fn spring_chain_spurts_from_the_third_spring() {
        let mut d = Danmaku::new(3);
        d.spring_chain(2);
        assert!(d.queue.is_empty(), "two springs are not a chain yet");
        d.spring_chain(3);
        assert_eq!(d.queue.len(), 2);
        d.queue.clear();
        d.spring_chain(9);
        assert_eq!(d.queue.len(), SPRING_CHAIN_BURST_MAX);
        for t in queued(&d) {
            assert!(!t.contains("{k}"), "{t}");
        }
        let filled = (0..copy::spring_chain().len()).map(|i| k_line(Pool::SpringChain, 9, i));
        assert!(filled.clone().any(|t| t.contains('9')));
        assert!(filled.clone().all(|t| t.chars().count() <= 28));
    }

    #[test]
    fn combo_break_grows_with_the_lost_combo() {
        let size = |lost: u32| {
            let mut d = Danmaku::new(4);
            d.combo_break(lost);
            d.queue.len()
        };
        assert_eq!(size(10), 0, "small combos break quietly");
        assert!((1..=2).contains(&size(15)));
        assert_eq!(size(30), 3);
        assert_eq!(size(60), 5);
        assert_eq!(size(150), 7);
        let filled: Vec<_> = (0..copy::combo_break().len())
            .map(|i| k_line(Pool::ComboBreak, 150, i))
            .collect();
        assert!(filled.iter().any(|t| t.contains("150")));
        assert!(
            filled
                .iter()
                .all(|t| !t.contains("{k}") && t.chars().count() <= 28)
        );
        let mut d = Danmaku::new(4);
        d.end_run(DeathContext {
            height_m: 3000,
            pb: false,
            short: false,
            high: true,
            cause: super::super::DeathCause::Fell,
            killer: None,
            peak_viewers: 0,
        });
        d.queue.clear();
        d.combo_break(80);
        assert!(d.queue.is_empty(), "no combo break chat on death");
    }

    #[test]
    fn death_burst_scales_with_peak_viewers() {
        assert_eq!(death_burst_size(0), 5);
        assert!((19..=21).contains(&death_burst_size(100)));
        assert!((49..=51).contains(&death_burst_size(1000)));
        assert_eq!(death_burst_size(u32::MAX), 80);
        let mut last = 0;
        for v in [0, 10, 100, 1000, 10_000, 100_000] {
            let n = death_burst_size(v);
            assert!(n >= last, "{v} viewers");
            last = n;
        }
        // The minimum holds below 1,000 m too, and every line is queued.
        for h in [50, 400, 3000] {
            let mut d = Danmaku::new(11);
            d.end_run(DeathContext {
                height_m: h,
                pb: false,
                short: h < 150,
                high: h >= 2500,
                cause: super::super::DeathCause::Fell,
                killer: None,
                peak_viewers: 0,
            });
            assert_eq!(d.queue.len(), 5, "{h} m");
        }
    }

    #[test]
    fn about_half_the_death_burst_names_the_cause() {
        let mut d = Danmaku::new(21);
        d.end_run(DeathContext {
            height_m: 3000,
            pb: false,
            short: false,
            high: false,
            cause: super::super::DeathCause::Enemy,
            killer: None,
            peak_viewers: 1000,
        });
        let texts: Vec<_> = d.queue.iter().map(|p| p.text).collect();
        let cause = texts
            .iter()
            .filter(|t| copy::cause_enemy().contains(t))
            .count();
        assert_eq!(texts.len(), death_burst_size(1000));
        assert_eq!(cause, texts.len().div_ceil(2), "{texts:?}");
        assert!(copy::cause_enemy().contains(&texts[0]), "cause leads");
        assert!(!copy::cause_enemy().contains(&texts[1]), "interleaved");
    }

    #[test]
    fn enemy_death_burst_mixes_generic_and_killer_lines() {
        for (kind, specific) in [
            (EnemyKind::Slime, copy::cause_slime()),
            (EnemyKind::Cloud, copy::cause_cloud()),
        ] {
            let mut d = Danmaku::new(21);
            d.end_run(DeathContext {
                height_m: 3000,
                pb: false,
                short: false,
                high: false,
                cause: super::super::DeathCause::Enemy,
                killer: Some(kind),
                peak_viewers: 1000,
            });
            let texts: Vec<_> = d.queue.iter().map(|p| p.text).collect();
            let generic = texts
                .iter()
                .filter(|t| copy::cause_enemy().contains(t))
                .count();
            let named = texts.iter().filter(|t| specific.contains(t)).count();
            assert_eq!(
                generic + named,
                texts.len().div_ceil(2),
                "{kind:?}: {texts:?}"
            );
            assert!(generic > 0 && named > 0, "{kind:?}: {texts:?}");
            assert!(copy::cause_enemy().contains(&texts[0]), "cause leads");
            assert!(!specific.contains(&texts[1]), "killer line interleaved");
        }
    }

    #[test]
    fn enemy_death_trickle_mixes_generic_and_killer_lines() {
        // Cause lines only draw inside the early window, so one seed yields a handful.
        let mut seen: Vec<&'static str> = Vec::new();
        for seed in 0..20 {
            let mut d = Danmaku::new(seed);
            d.end_run(DeathContext {
                height_m: 5000,
                pb: false,
                short: false,
                high: true,
                cause: super::super::DeathCause::Enemy,
                killer: Some(EnemyKind::Cloud),
                peak_viewers: 0,
            });
            d.queue.clear();
            d.comments.clear();
            for _ in 0..60 * 20 {
                d.update(DT, 5000, 0);
                for c in &d.comments {
                    if !seen.contains(&c.text) {
                        seen.push(c.text);
                    }
                }
            }
        }
        assert!(
            seen.iter().any(|t| copy::cause_enemy().contains(t)),
            "no generic enemy line in the trickle"
        );
        assert!(
            seen.iter().any(|t| copy::cause_cloud().contains(t)),
            "no cloud line in the trickle"
        );
    }

    #[test]
    fn after_death_trickle_never_stops() {
        let ctx = DeathContext {
            height_m: 5000,
            pb: true,
            short: false,
            high: false,
            cause: super::super::DeathCause::Glass,
            killer: None,
            peak_viewers: 0,
        };
        let mut d = Danmaku::new(12);
        d.end_run(ctx);
        let mut spawned = Vec::new();
        let mut seen_count = d.queue.len();
        let mut t = 0.0;
        while t < 240.0 {
            d.update(DT, 5000, 0);
            if d.queue.len() + d.comments.len() != seen_count {
                seen_count = d.queue.len() + d.comments.len();
                spawned.push(t);
            }
            t += DT;
        }
        assert!(spawned.len() > 30, "trickle stalled: {spawned:?}");
        let d = &d;
        let p = d.death.as_ref().unwrap().pacing;
        assert!(p.ceiling <= 3.5 + 1e-6, "5000m ceiling");
        assert!(p.taper <= 1.04 + 1e-6);
    }

    #[test]
    fn death_pacing_matches_the_table_and_interpolates() {
        let mut rng = Rng::new(1);
        let mut row = |h| {
            let p = death_pacing(h, &mut rng);
            (p.interval_min, p.interval_max, p.taper, p.ceiling)
        };
        assert_eq!(row(300), (5.0, 8.0, 1.0, 8.0));
        assert_eq!(row(1000), (2.0, 3.0, 1.06, 6.0));
        assert_eq!(row(2500), (1.2, 2.0, 1.05, 4.5));
        assert_eq!(row(5000), (0.7, 1.5, 1.04, 3.5));
        assert_eq!(row(9000), (0.7, 1.5, 1.04, 3.5), "flat above 5,000 m");
        let (lo, hi, _, ceil) = row(1750);
        assert!((1.2..=2.0).contains(&lo) && (2.0..=3.0).contains(&hi));
        assert!((4.5..=6.0).contains(&ceil));
    }

    #[test]
    fn after_death_trickle_interval_respects_the_ceiling() {
        let mut d = Danmaku::new(21);
        d.end_run(DeathContext {
            height_m: 1200,
            pb: false,
            short: false,
            high: false,
            cause: super::super::DeathCause::Fell,
            killer: None,
            peak_viewers: 0,
        });
        let ceiling = d.death.as_ref().unwrap().pacing.ceiling;
        for _ in 0..60 * 120 {
            d.update(DT, 1200, 0);
            let t = d.death.as_ref().unwrap().trickle_t;
            assert!(t <= ceiling + 1e-4, "trickle interval {t} over {ceiling}");
        }
    }

    #[test]
    fn below_1000_death_trickle_is_lurkers_only() {
        let mut d = Danmaku::new(22);
        d.end_run(DeathContext {
            height_m: 400,
            pb: false,
            short: false,
            high: false,
            cause: super::super::DeathCause::Fell,
            killer: None,
            peak_viewers: 0,
        });
        d.queue.clear();
        for _ in 0..60 * 120 {
            d.update(DT, 400, 0);
            for c in &d.comments {
                assert!(
                    copy::waiting().contains(&c.text) || copy::encourage().contains(&c.text),
                    "non-lurker line after a quiet run: {}",
                    c.text
                );
            }
        }
    }

    #[test]
    fn waiting_lines_need_twenty_seconds_on_the_game_over_screen() {
        let ctx = |h| DeathContext {
            height_m: h,
            pb: false,
            short: false,
            high: false,
            cause: super::super::DeathCause::Fell,
            killer: None,
            peak_viewers: 0,
        };
        for (seed, h) in [(31, 400), (32, 900), (33, 3000)] {
            let mut d = Danmaku::new(seed);
            d.end_run(ctx(h));
            d.queue.clear();
            d.comments.clear();
            let mut first_seen: std::collections::HashMap<&'static str, f32> = Default::default();
            let mut t = 0.0;
            while t < 60.0 {
                d.update(DT, h, 0);
                t += DT;
                for c in &d.comments {
                    first_seen.entry(c.text).or_insert(t);
                }
            }
            let waiting: Vec<_> = first_seen
                .iter()
                .filter(|(text, _)| copy::waiting().contains(text))
                .collect();
            assert!(!waiting.is_empty(), "{h} m: no waiting line ever appeared");
            for (text, at) in waiting {
                assert!(
                    *at > DEATH_WAITING_AFTER,
                    "{h} m: waiting line {text:?} at {at:.2} s"
                );
            }
        }
    }

    #[test]
    fn stuck_line_fires_once_per_stall_after_five_seconds() {
        let mut d = Danmaku::new(41);
        d.set_frequency(1.0);
        let mut h = 100;
        d.update(DT, h, 0);
        d.queue.clear();
        d.comments.clear();
        let stuck_seen = |d: &Danmaku| {
            d.queue.iter().any(|p| copy::stuck().contains(&p.text))
                || d.comments.iter().any(|c| copy::stuck().contains(&c.text))
        };
        let mut t = 0.0;
        while t < STUCK_AFTER - 0.5 {
            d.update(DT, h, 0);
            t += DT;
            assert!(
                !stuck_seen(&d),
                "stuck line at {t:.2} s, before the stall threshold"
            );
        }
        for _ in 0..60 {
            d.update(DT, h, 0);
        }
        assert!(
            d.stuck_fired && stuck_seen(&d),
            "no stuck line after the stall"
        );

        h += 1;
        d.update(DT, h, 0);
        assert!(!d.stuck_fired, "rising height should re-arm the stuck line");
        assert!(!d.stuck());
    }

    #[test]
    fn death_burst_puts_context_first() {
        let mut d = Danmaku::new(13);
        d.end_run(DeathContext {
            height_m: 3000,
            pb: true,
            short: false,
            high: false,
            cause: super::super::DeathCause::Enemy,
            killer: None,
            peak_viewers: 0,
        });
        let texts: Vec<_> = d.queue.iter().map(|p| p.text).collect();
        assert!(
            copy::pb_death().contains(&texts[0]),
            "a PB leads: {texts:?}"
        );
        assert!(
            texts.iter().any(|t| copy::cause_enemy().contains(t)),
            "cause lines missing: {texts:?}"
        );
        let mut high = Danmaku::new(13);
        high.end_run(DeathContext {
            height_m: 4000,
            pb: false,
            short: false,
            high: true,
            cause: super::super::DeathCause::Fell,
            killer: None,
            peak_viewers: 0,
        });
        let texts: Vec<_> = high.queue.iter().map(|p| p.text).collect();
        assert!(
            texts.iter().any(|t| copy::high_run().contains(t)),
            "{texts:?}"
        );
        assert!(texts.iter().any(|t| copy::lament().contains(t)));
    }

    #[test]
    fn clear_resets_death_pacing() {
        let mut d = Danmaku::new(14);
        d.end_run(DeathContext {
            height_m: 5000,
            pb: false,
            short: false,
            high: true,
            cause: super::super::DeathCause::Fell,
            killer: None,
            peak_viewers: 0,
        });
        for _ in 0..600 {
            d.update(DT, 5000, 0);
        }
        d.clear();
        assert!(d.death.is_none(), "clear drops the death pacing");
    }

    #[test]
    fn combo_raises_chat_activity() {
        assert_eq!(combo_bonus(0), 0.0);
        assert!((combo_bonus(10) - 0.10).abs() < 1e-6);
        assert_eq!(combo_bonus(25), COMBO_BONUS_CAP);
        assert_eq!(combo_bonus(100), COMBO_BONUS_CAP, "capped");

        // Same height, more combo -> more comments per minute.
        let count = |combo: u32| {
            let mut best = 0;
            for seed in 0..30 {
                let mut d = Danmaku::new(seed);
                d.set_combo(combo);
                let lines = climb(&mut d, 60.0, 2500, 0.0, 0.6, 0);
                best = best.max(lines.len());
            }
            best
        };
        let (plain, hot) = (count(0), count(30));
        assert!(plain < hot, "combo 0: {plain} vs combo 30: {hot}");
        // The combined curve is capped at 1.0.
        let mut d = Danmaku::new(1);
        d.height_m = 5000;
        d.set_combo(100);
        assert_eq!(d.activity_total(), 1.0);
    }

    /// A long seeded run at `freq`: climb slowly with viewer-scaled rolls. Returns the
    /// total superchat money, the superchat count, and regular (non-paying) comments.
    fn run_with_frequency(freq: f32, seed: u64) -> (u64, usize, usize) {
        let mut d = Danmaku::new(seed);
        d.set_frequency(freq);
        d.set_viewers(4000);
        let (mut money, mut supers, mut regular) = (0u64, 0usize, 0usize);
        for step in 0..60 * 180 {
            let h = 100 + step as u32 / 3;
            d.update(DT, h, 0);
            let spawned = d.take_superchat_spawns();
            money += spawned.iter().map(|(a, _)| u64::from(*a)).sum::<u64>();
            supers += spawned.len();
            regular += d.comments.len();
            d.comments.clear();
        }
        (money, supers, regular)
    }

    #[test]
    fn superchat_money_is_identical_at_every_frequency() {
        let levels = [
            ChatFrequency::None,
            ChatFrequency::Few,
            ChatFrequency::Normal,
            ChatFrequency::Lot,
            ChatFrequency::Abundant,
        ];
        let (base_money, base_supers, _) =
            run_with_frequency(ChatFrequency::Normal.multiplier(), 7);
        assert!(base_money > 0, "the simulation never paid out");
        for level in levels {
            let (money, supers, _) = run_with_frequency(level.multiplier(), 7);
            assert_eq!((money, supers), (base_money, base_supers), "{level:?}");
        }
    }

    #[test]
    fn regular_comment_count_scales_with_the_frequency() {
        let count = |freq: f32| {
            (0..8u64)
                .map(|seed| {
                    let mut d = Danmaku::new(seed);
                    d.set_frequency(freq);
                    let mut seen = 0usize;
                    for step in 0..60 * 120 {
                        let h = 100 + step as u32 / 3;
                        d.update(DT, h, 1);
                        for c in &d.comments {
                            if !matches!(c.tint, Tint::Superchat { .. }) {
                                seen += 1;
                            }
                        }
                        d.comments.clear();
                    }
                    seen
                })
                .sum::<usize>()
        };
        let none = count(ChatFrequency::None.multiplier());
        let few = count(ChatFrequency::Few.multiplier());
        let normal = count(ChatFrequency::Normal.multiplier());
        let lot = count(ChatFrequency::Lot.multiplier());
        let abundant = count(ChatFrequency::Abundant.multiplier());
        assert_eq!(none, 0, "NONE shows only superchats");
        assert!(
            few < normal && normal < lot && lot < abundant,
            "{few} {normal} {lot} {abundant}"
        );
        assert!(
            (normal as f32 / few as f32) > 1.5,
            "A FEW should be much sparser: {few} vs {normal}"
        );
    }

    #[test]
    fn frequency_helpers_map_levels_to_multipliers() {
        assert_eq!(ChatFrequency::from_id("nope"), ChatFrequency::Normal);
        assert_eq!(ChatFrequency::from_id("abundant").multiplier(), 2.5);
        assert_eq!(ChatFrequency::None.multiplier(), 0.0);
        assert_eq!(ChatFrequency::Abundant.next(), ChatFrequency::None);
        assert_eq!(ChatFrequency::Normal.label(), "NORMAL");
    }

    #[test]
    fn superchat_chance_scales_with_viewers() {
        let count = |viewers: u32| {
            let mut d = Danmaku::new(3);
            d.set_viewers(viewers);
            let mut n = 0;
            for _ in 0..3000 {
                if d.try_spawn("www", copy::NO_ATTRS, 1.0, false)
                    && matches!(d.comments.last().unwrap().tint, Tint::Superchat { .. })
                {
                    n += 1;
                }
                d.comments.clear();
            }
            n
        };
        let base = count(12);
        let mid = count(5000);
        let high = count(20000);
        assert!(base < mid && mid < high, "{base} {mid} {high}");
    }

    #[test]
    fn superchat_payout_amount_scales_with_height() {
        let mut d = Danmaku::new(5);
        d.set_viewers(25000);
        d.height_m = 5000;
        let mut spawned = false;
        for _ in 0..500 {
            if d.try_spawn("www", copy::NO_ATTRS, 1.0, false)
                && matches!(d.comments.last().unwrap().tint, Tint::Superchat { .. })
            {
                spawned = true;
                break;
            }
            d.comments.clear();
        }
        assert!(spawned, "no superchat spawned at a 0.40 roll");
        let spawns = d.take_superchat_spawns();
        assert_eq!(spawns.len(), 1, "{spawns:?}");
        let (amount, y) = spawns[0];
        // rand(4..10) + floor(5000 / 500)
        assert!((14..=20).contains(&amount), "{amount} at 5,000 m");
        assert!((BAND_TOP..=BAND_BOTTOM).contains(&y));
        assert!(d.take_superchat_spawns().is_empty());
    }

    #[test]
    fn no_superchats_while_staying_in_place() {
        let mut d = Danmaku::new(11);
        d.set_viewers(25000); // roll capped at 0.40
        // Climbing: height goes up every step, superchats can spawn.
        let mut climbed = 0;
        for i in 1..=60u32 {
            d.update(DT, i * 2, 0);
            if d.try_spawn("www", copy::NO_ATTRS, 1.0, false)
                && matches!(d.comments.last().unwrap().tint, Tint::Superchat { .. })
            {
                climbed += 1;
            }
            d.comments.clear();
        }
        assert!(climbed > 0, "no superchats while climbing");
        d.take_superchat_spawns();
        d.queue.clear();

        // Staying in place: height not going up. Let the climb window expire first
        // (1.5 s > CLIMB_WINDOW_S), then every spawn must stay a regular comment.
        let h = 120;
        for _ in 0..90 {
            d.update(DT, h, 0);
        }
        assert!(!d.climbing(), "stall should end the climb window");
        for _ in 0..60 {
            d.update(DT, h, 0);
            if d.try_spawn("www", copy::NO_ATTRS, 1.0, false) {
                assert!(
                    matches!(d.comments.last().unwrap().tint, Tint::Regular),
                    "superchat spawned while staying in place"
                );
            }
            d.comments.clear();
        }
        assert!(
            d.take_superchat_spawns().is_empty(),
            "superchat paid out while staying in place"
        );

        // A forced surge is suppressed too while staying in place.
        d.superchat_surge(3);
        for _ in 0..120 {
            d.update(DT, h, 0);
            d.comments.clear();
        }
        assert!(
            d.take_superchat_spawns().is_empty(),
            "forced surge paid out while staying in place"
        );
    }

    #[test]
    fn milestone_bursts_guarantee_a_superchat_at_any_combo() {
        for combo in [0, 25, 100] {
            for seed in 0..40u64 {
                let mut d = Danmaku::new(seed);
                d.set_viewers(12); // the lowest possible roll
                d.set_combo(combo);
                d.time = 1.0;
                d.last_rise_t = 0.0; // climbing
                d.height_m = 1000;
                d.burst_mixed_pay(Pool::M1000, 3, &[], 1);
                assert!(
                    d.queue.iter().any(|p| matches!(p.pay, Pay::Yes(_))),
                    "seed {seed} combo {combo}: no guaranteed superchat in the 1,000 m burst"
                );
            }
        }
        // The guarantee survives CHAT NONE: a paying line is always kept.
        let mut d = Danmaku::new(1);
        d.set_viewers(12);
        d.set_frequency(0.0);
        d.time = 1.0;
        d.last_rise_t = 0.0;
        d.height_m = 500;
        d.burst_mixed_pay(Pool::M500, 1, &[], 1);
        assert!(
            d.queue.iter().any(|p| matches!(p.pay, Pay::Yes(_))),
            "the guaranteed superchat must show at every frequency"
        );
        // ...but `{superchat: false}` lines stay non-paying even under the guarantee.
        let mut d = Danmaku::new(2);
        d.set_viewers(12);
        d.time = 1.0;
        d.last_rise_t = 0.0;
        d.height_m = 1000;
        let picks: Vec<(Pool, &'static str, f32)> =
            vec![(Pool::Ambient, "first!{superchat: false}", 1.0)];
        d.enqueue(picks, false, 1);
        assert!(d.queue.iter().all(|p| p.pay == Pay::No));
    }

    #[test]
    fn combo_above_40_forces_a_superchat_every_few_seconds() {
        let mut d = Danmaku::new(9);
        d.set_viewers(12); // viewer term alone would be ~6%
        d.set_combo(COMBO_SUPERCHAT_FROM + 1);
        // Climb slowly for 20 s and record when superchats spawn.
        let mut spawn_times: Vec<f32> = Vec::new();
        for step in 0..60 * 20 {
            let h = 100 + step as u32 / 6; // rises every 0.1 s: always climbing
            d.update(DT, h, 0);
            if !d.take_superchat_spawns().is_empty() {
                spawn_times.push(d.time);
            }
            d.comments.clear();
        }
        assert!(
            spawn_times.len() >= 5,
            "only {} superchats in 20 s",
            spawn_times.len()
        );
        let mut prev = 0.0;
        for &t in &spawn_times {
            assert!(
                t - prev <= SUPERCHAT_COMBO_GAP_S + 2.0 * DT,
                "gap {:.2}s > {:.2}s at t={t}",
                t - prev,
                SUPERCHAT_COMBO_GAP_S
            );
            prev = t;
        }
    }

    #[test]
    fn combo_guarantee_only_above_40_and_only_while_climbing() {
        let mut d = Danmaku::new(9);
        d.set_viewers(12);
        d.time = 100.0;
        d.last_rise_t = 100.0; // climbing
        d.height_m = 100;
        // Exactly 40 is not above 40: no forced superchat even with a long gap.
        d.set_combo(COMBO_SUPERCHAT_FROM);
        d.combo_superchat_tick();
        assert!(d.take_superchat_spawns().is_empty());
        // Above 40 with a gap past the cap: one forced superchat spawns.
        d.set_combo(COMBO_SUPERCHAT_FROM + 1);
        d.combo_superchat_tick();
        assert_eq!(d.take_superchat_spawns().len(), 1);
        // ...but not while staying in place (owner rule still gates the roll).
        d.last_rise_t = 0.0; // climb window long expired
        d.last_superchat_t = 0.0;
        d.combo_superchat_tick();
        assert!(d.take_superchat_spawns().is_empty());
    }

    #[test]
    fn no_superchats_after_death() {
        let mut d = Danmaku::new(7);
        d.set_viewers(25000);
        d.end_run(DeathContext {
            height_m: 3000,
            pb: false,
            short: false,
            high: true,
            cause: super::super::DeathCause::Fell,
            killer: None,
            peak_viewers: 0,
        });
        d.queue.clear();
        d.comments.clear();
        for _ in 0..500 {
            if d.try_spawn("www", copy::NO_ATTRS, 0.5, false) {
                assert!(
                    matches!(
                        d.comments.last().unwrap().tint,
                        Tint::Regular | Tint::Colored(_)
                    ),
                    "superchat after death"
                );
            }
            d.comments.clear();
        }
        assert!(d.take_superchat_spawns().is_empty());
    }

    #[test]
    fn text_width_matches_metrics() {
        assert!((text_width("www", 17.0) - 3.0 * 0.778 * 17.0).abs() < 1e-3);
        assert!(text_width("1000M VERIFIED!!", 20.0) < 480.0 - GAP);
    }

    #[test]
    fn text_width_estimates_non_latin_glyphs() {
        let em = 100.0;
        let w = |c: char| text_width(&c.to_string(), em);
        assert_eq!(w('・'), em, "kana middle dot");
        assert_eq!(w('漢'), em, "CJK ideograph");
        assert_eq!(w('ー'), em, "katakana prolonged sound mark");
        assert_eq!(w('｀'), em, "fullwidth grave accent");
        assert_eq!(w('ﾟ'), em / 2.0, "halfwidth katakana ring");
        assert_eq!(w('┻'), em, "box drawing");
        assert_eq!(w('ω'), 0.6 * em, "Greek small omega");
        assert_eq!(w('Σ'), 0.6 * em, "Greek capital sigma");
        assert_eq!(w('⊙'), 0.8 * em, "circled dot");
        assert!(text_width("(´・ω・`)", 20.0) > text_width("(´ω`)", 20.0) + 20.0);
    }

    #[test]
    fn kaomoji_font_only_for_lines_beyond_latin_1() {
        assert!(!needs_kaomoji_font("no scuff today?!"));
        assert!(!needs_kaomoji_font("café résumé"));
        assert!(needs_kaomoji_font("(・∀・)"));
        assert!(needs_kaomoji_font("┻━┻ ︵ヽ(`Д´)ﾉ︵ ┻━┻"));
    }
}
