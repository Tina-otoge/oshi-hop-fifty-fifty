//! Rare special events (owner request, DESIGN §2.7): above 1,000 m a per-screen roll
//! can start a short gauntlet that forces the generator into one theme. The event zone
//! begins at the generation frontier (a screen or so above the roll), and the alert and
//! screen glow fire only once the player reaches that start line; a surge of superchats
//! pays out when the climb passes the finish line. The time-bound kinds (Money Rush,
//! Stream Raid) are the exception: they trigger at random times on their own timer and
//! last a fixed number of seconds, so standing still never farms them.

use macroquad::color::Color;

use crate::render::palette::rgb;
use crate::rng::Rng;

/// Events never roll below this height (owner: "only after 1K").
pub const EVENT_MIN_M: u32 = 1000;
/// One screen is 800 px = 80 m (10 px = 1 m).
pub const SCREEN_M: u32 = 80;
/// Per-screen trigger chance above `EVENT_MIN_M`. With the post-event cooldown this
/// averages roughly one event per ~2,000 m climbed (owner: "must not occur often").
pub const EVENT_ROLL_CHANCE: f32 = 0.04;
/// Quiet stretch after an event ends before another can roll (5 screens).
pub const EVENT_COOLDOWN_M: u32 = 5 * SCREEN_M;
/// Superchats queued when any event completes.
pub const EVENT_SURGE_LINES: usize = 8;
/// Money Rush: forced superchats while the event is active.
pub const MONEY_RUSH_TICK_S: f32 = 0.5;
pub const MONEY_RUSH_PER_TICK: usize = 2;
/// Time-bound events (Money Rush, Stream Raid) are not height-bound: they trigger on
/// their own random timer (one roll every `TIMED_EVENT_ROLL_EVERY_S` above
/// `EVENT_MIN_M`, after a `TIMED_EVENT_COOLDOWN_S` quiet stretch) and last a fixed
/// `duration_s()` no matter the height, so standing still never farms them.
pub const TIMED_EVENT_ROLL_EVERY_S: f32 = 1.0;
pub const TIMED_EVENT_COOLDOWN_S: f32 = 60.0;
/// Money Rush: forced superchats while the event is active.
pub const MONEY_RUSH_CHANCE: f32 = 1.0 / 90.0;
pub const MONEY_RUSH_DURATION_S: f32 = 10.0;
/// Stream Raid: time-bound like Money Rush, rolled on the same timer right after the
/// Money Rush roll. The chat floods with comments but superchats get rarer.
pub const STREAM_RAID_CHANCE: f32 = 1.0 / 120.0;
pub const STREAM_RAID_DURATION_S: f32 = 12.0;
/// Debug `--event` cycle: the first this many meters are normal, then an event is
/// forced, then this many meters of normal after it finishes, and so on forever.
pub const DEBUG_EVENT_MIN_M: u32 = 100;
pub const DEBUG_EVENT_COOLDOWN_M: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    /// Only break-after-use pads on the path; each breaks once its bounce budget is spent.
    BreakGauntlet,
    /// Only moving pads on the guaranteed path.
    MovingGauntlet,
    /// Only jumps that need the screen wrap to reach the next pad.
    LoopGauntlet,
    /// Lots of superchats at once.
    MoneyRush,
    /// Lots of enemies.
    EnemySwarm,
    /// Lots of power-ups.
    PowerShower,
    /// Chat floods with comments, superchats get rarer.
    StreamRaid,
    /// Every pad carries a bunny spring.
    BunnyParadise,
}

pub const EVENT_KINDS: [EventKind; 8] = [
    EventKind::BreakGauntlet,
    EventKind::MovingGauntlet,
    EventKind::LoopGauntlet,
    EventKind::MoneyRush,
    EventKind::EnemySwarm,
    EventKind::PowerShower,
    EventKind::StreamRaid,
    EventKind::BunnyParadise,
];

/// Kinds the per-screen height roll picks from. Money Rush is excluded: it is
/// time-bound and triggers on its own random timer instead (see `update_event`).
const ZONE_KINDS: [EventKind; 6] = [
    EventKind::BreakGauntlet,
    EventKind::MovingGauntlet,
    EventKind::LoopGauntlet,
    EventKind::EnemySwarm,
    EventKind::PowerShower,
    EventKind::BunnyParadise,
];

impl EventKind {
    /// A random height-bound kind for the per-screen roll (never Money Rush).
    pub fn roll(rng: &mut Rng) -> Self {
        *rng.pick(&ZONE_KINDS)
    }

    /// Money Rush and Stream Raid end on the clock, not at a height.
    pub fn time_bound(self) -> bool {
        matches!(self, EventKind::MoneyRush | EventKind::StreamRaid)
    }

    /// Run seconds a time-bound kind lasts.
    pub fn duration_s(self) -> f32 {
        match self {
            EventKind::StreamRaid => STREAM_RAID_DURATION_S,
            _ => MONEY_RUSH_DURATION_S,
        }
    }

    /// Stable name in milestone conditions (`cleared_<id>`, `seen_<id>`) and the save.
    pub fn id(self) -> &'static str {
        match self {
            EventKind::BreakGauntlet => "break_gauntlet",
            EventKind::MovingGauntlet => "moving_gauntlet",
            EventKind::LoopGauntlet => "wrap_loop",
            EventKind::MoneyRush => "money_rush",
            EventKind::EnemySwarm => "enemy_swarm",
            EventKind::PowerShower => "power_shower",
            EventKind::StreamRaid => "stream_raid",
            EventKind::BunnyParadise => "bunny_paradise",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        EVENT_KINDS.into_iter().find(|k| k.id() == id)
    }

    /// Position in [`EVENT_KINDS`], for per-kind run counters.
    pub fn index(self) -> usize {
        EVENT_KINDS.iter().position(|&k| k == self).unwrap_or(0)
    }

    pub fn label(self) -> &'static str {
        match self {
            EventKind::BreakGauntlet => "BREAK PLATFORMS GAUNTLET",
            EventKind::MovingGauntlet => "MOVING PLATFORMS MADNESS",
            EventKind::LoopGauntlet => "WRAP LOOP",
            EventKind::MoneyRush => "MONEY RUSH",
            EventKind::EnemySwarm => "ENEMY SWARM",
            EventKind::PowerShower => "POWER SHOWER",
            EventKind::StreamRaid => "STREAM RAID",
            EventKind::BunnyParadise => "BNUY PARADISE",
        }
    }

    /// Lowercase name substituted for `{k}` in special-event chat lines.
    pub fn chat_name(self) -> &'static str {
        match self {
            EventKind::BreakGauntlet => "break gauntlet",
            EventKind::MovingGauntlet => "moving madness",
            EventKind::LoopGauntlet => "wrap loop",
            EventKind::MoneyRush => "money rush",
            EventKind::EnemySwarm => "enemy swarm",
            EventKind::PowerShower => "power shower",
            EventKind::StreamRaid => "stream raid",
            EventKind::BunnyParadise => "bnuy paradise",
        }
    }

    /// Screen-glow color while the event is active.
    pub fn glow(self) -> Color {
        match self {
            EventKind::BreakGauntlet => rgb(0x94A3B8),
            EventKind::MovingGauntlet => rgb(0x38BDF8),
            EventKind::LoopGauntlet => rgb(0xC084FC),
            EventKind::MoneyRush => rgb(0xFACC15),
            EventKind::EnemySwarm => rgb(0xF43F5E),
            EventKind::PowerShower => rgb(0xA3E635),
            EventKind::StreamRaid => rgb(0x9146FF),
            EventKind::BunnyParadise => rgb(0xF9A8D4),
        }
    }

    /// Zone duration range in screens (owner: gauntlets 3-5 screens, wrap loop 2-3).
    /// Height-bound kinds only; Money Rush lasts `MONEY_RUSH_DURATION_S` instead.
    pub fn screens(self) -> (i32, i32) {
        match self {
            EventKind::LoopGauntlet => (2, 3),
            _ => (3, 5),
        }
    }
}

/// Debug `--event <kind>` mode: forces the event cycle (100 m normal, event, 100 m
/// normal, ...) instead of the rare per-screen roll. `All` rolls a random kind each
/// cycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugEvent {
    All,
    Kind(EventKind),
}

impl DebugEvent {
    /// CLI names: a short alias per kind plus the internal ids, and `all`.
    pub fn parse(s: &str) -> Option<Self> {
        let kind = match s {
            "all" => return Some(DebugEvent::All),
            "break" | "break_gauntlet" => EventKind::BreakGauntlet,
            "moving" | "moving_gauntlet" => EventKind::MovingGauntlet,
            "wrap" | "loop" | "wrap_loop" => EventKind::LoopGauntlet,
            "money" | "money_rush" => EventKind::MoneyRush,
            "enemy" | "swarm" | "enemy_swarm" => EventKind::EnemySwarm,
            "power" | "shower" | "power_shower" => EventKind::PowerShower,
            "raid" | "stream_raid" => EventKind::StreamRaid,
            "bunny" | "bnuy" | "bunny_paradise" => EventKind::BunnyParadise,
            _ => return None,
        };
        Some(DebugEvent::Kind(kind))
    }

    /// Accepted `--event` values for the usage line.
    pub fn usage() -> &'static str {
        "all|break|moving|wrap|money|enemy|power|raid|bunny"
    }

    /// The kind to start this cycle; `all` covers every kind, including the
    /// time-bound ones.
    pub fn roll(self, rng: &mut Rng) -> EventKind {
        match self {
            DebugEvent::All => *rng.pick(&EVENT_KINDS),
            DebugEvent::Kind(k) => k,
        }
    }
}

/// A running event. Height-bound kinds ("zones") start at `start_m` and complete at
/// `start_m + duration_m`; Money Rush is time-bound and completes at `end_t`.
#[derive(Clone, Copy, Debug)]
pub struct ActiveEvent {
    pub kind: EventKind,
    pub start_m: u32,
    pub duration_m: u32,
    /// Run-time window of a time-bound event (`start_t`..`end_t`).
    pub start_t: f32,
    pub end_t: f32,
    /// Set once the start line is reached (zone events) or at once (time-bound ones);
    /// the alert, chat burst and screen glow fire then, not at the roll.
    pub announced: bool,
}

impl ActiveEvent {
    /// `start_m` is where a zone event begins: the generation frontier at the roll,
    /// above the visible screen, where the event-themed content starts spawning.
    /// `start_t` is the run time the event started (for time-bound events).
    pub fn new(kind: EventKind, rng: &mut Rng, start_m: u32, start_t: f32) -> Self {
        let (lo, hi) = kind.screens();
        let screens = rng.range_i32(lo, hi + 1) as u32;
        let (duration_m, end_t) = if kind.time_bound() {
            (0, start_t + kind.duration_s())
        } else {
            (screens * SCREEN_M, 0.0)
        };
        ActiveEvent {
            kind,
            start_m,
            duration_m,
            start_t,
            end_t,
            announced: false,
        }
    }

    /// Time-bound events (Money Rush) end on the clock, not at a height.
    pub fn time_bound(&self) -> bool {
        self.kind.time_bound()
    }

    /// Height of the checkered finish line at the end of a zone event.
    pub fn end_m(&self) -> u32 {
        self.start_m + self.duration_m
    }

    /// 0.0 at the start, 1.0 at completion.
    pub fn progress(&self, height_m: u32, now_t: f32) -> f32 {
        if self.time_bound() {
            let span = self.end_t - self.start_t;
            if span <= 0.0 {
                return 1.0;
            }
            ((now_t - self.start_t) / span).clamp(0.0, 1.0)
        } else if self.duration_m == 0 {
            1.0
        } else {
            ((height_m.saturating_sub(self.start_m)) as f32 / self.duration_m as f32)
                .clamp(0.0, 1.0)
        }
    }

    pub fn finished(&self, height_m: u32, now_t: f32) -> bool {
        if self.time_bound() {
            now_t >= self.end_t
        } else {
            height_m >= self.end_m()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_event_flag_parses_aliases_and_ids() {
        assert_eq!(DebugEvent::parse("all"), Some(DebugEvent::All));
        assert_eq!(
            DebugEvent::parse("break"),
            Some(DebugEvent::Kind(EventKind::BreakGauntlet))
        );
        assert_eq!(
            DebugEvent::parse("moving"),
            Some(DebugEvent::Kind(EventKind::MovingGauntlet))
        );
        assert_eq!(
            DebugEvent::parse("wrap"),
            Some(DebugEvent::Kind(EventKind::LoopGauntlet))
        );
        assert_eq!(
            DebugEvent::parse("money"),
            Some(DebugEvent::Kind(EventKind::MoneyRush))
        );
        assert_eq!(
            DebugEvent::parse("enemy"),
            Some(DebugEvent::Kind(EventKind::EnemySwarm))
        );
        assert_eq!(
            DebugEvent::parse("power"),
            Some(DebugEvent::Kind(EventKind::PowerShower))
        );
        // Internal ids work too.
        for kind in EVENT_KINDS {
            assert_eq!(DebugEvent::parse(kind.id()), Some(DebugEvent::Kind(kind)));
        }
        assert_eq!(DebugEvent::parse("nope"), None);
        assert_eq!(DebugEvent::parse(""), None);
    }

    #[test]
    fn debug_event_all_rolls_a_real_kind() {
        let mut rng = Rng::new(7);
        for _ in 0..20 {
            let kind = DebugEvent::All.roll(&mut rng);
            assert!(EVENT_KINDS.contains(&kind));
        }
        assert_eq!(
            DebugEvent::Kind(EventKind::EnemySwarm).roll(&mut rng),
            EventKind::EnemySwarm
        );
    }

    #[test]
    fn height_roll_never_picks_money_rush() {
        let mut rng = Rng::new(11);
        for _ in 0..300 {
            assert_ne!(EventKind::roll(&mut rng), EventKind::MoneyRush);
        }
    }

    #[test]
    fn money_rush_is_time_bound_not_height_bound() {
        let mut rng = Rng::new(1);
        let rush = ActiveEvent::new(EventKind::MoneyRush, &mut rng, 1000, 50.0);
        assert!(rush.time_bound());
        assert_eq!(rush.duration_m, 0);
        // Any height is "reached" before the clock runs out...
        assert!(!rush.finished(u32::MAX, 50.0));
        assert!(!rush.finished(0, 50.0 + MONEY_RUSH_DURATION_S - 0.1));
        // ...and it ends on the clock even at height 0.
        assert!(rush.finished(0, 50.0 + MONEY_RUSH_DURATION_S));
        let p = rush.progress(0, 50.0 + MONEY_RUSH_DURATION_S / 2.0);
        assert!((0.49..=0.51).contains(&p), "{p}");
        let zone = ActiveEvent::new(EventKind::EnemySwarm, &mut rng, 1000, 0.0);
        assert!(!zone.time_bound());
        assert!(zone.finished(zone.end_m(), 0.0));
        assert!(!zone.finished(zone.end_m() - 1, 9999.0));
    }
}
