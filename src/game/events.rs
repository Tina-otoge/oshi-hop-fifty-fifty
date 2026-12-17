//! Rare special events (owner request, DESIGN §2.7): above 1,000 m a per-screen roll
//! can start a short gauntlet that forces the generator into one theme. The event zone
//! begins at the generation frontier (a screen or so above the roll), and the alert and
//! screen glow fire only once that start line scrolls into view; a surge of superchats
//! pays out when the climb passes the finish line.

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
}

pub const EVENT_KINDS: [EventKind; 6] = [
    EventKind::BreakGauntlet,
    EventKind::MovingGauntlet,
    EventKind::LoopGauntlet,
    EventKind::MoneyRush,
    EventKind::EnemySwarm,
    EventKind::PowerShower,
];

impl EventKind {
    pub fn roll(rng: &mut Rng) -> Self {
        *rng.pick(&EVENT_KINDS)
    }

    /// Stable name in milestone conditions (`cleared_<id>`, `seen_<id>`) and the save.
    pub fn id(self) -> &'static str {
        match self {
            EventKind::BreakGauntlet => "break_gauntlet",
            EventKind::MovingGauntlet => "conveyor_gauntlet",
            EventKind::LoopGauntlet => "wrap_loop",
            EventKind::MoneyRush => "money_rush",
            EventKind::EnemySwarm => "enemy_swarm",
            EventKind::PowerShower => "power_shower",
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
            EventKind::MovingGauntlet => "CONVEYOR ONLY",
            EventKind::LoopGauntlet => "WRAP LOOP",
            EventKind::MoneyRush => "MONEY RUSH",
            EventKind::EnemySwarm => "ENEMY SWARM",
            EventKind::PowerShower => "POWER SHOWER",
        }
    }

    /// Lowercase name substituted for `{k}` in special-event chat lines.
    pub fn chat_name(self) -> &'static str {
        match self {
            EventKind::BreakGauntlet => "break gauntlet",
            EventKind::MovingGauntlet => "conveyor",
            EventKind::LoopGauntlet => "wrap loop",
            EventKind::MoneyRush => "money rush",
            EventKind::EnemySwarm => "enemy swarm",
            EventKind::PowerShower => "power shower",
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
        }
    }

    /// Duration range in screens (owner: gauntlets 3-5 screens, wrap loop 2-3).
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
            "moving" | "conveyor" | "conveyor_gauntlet" => EventKind::MovingGauntlet,
            "wrap" | "loop" | "wrap_loop" => EventKind::LoopGauntlet,
            "money" | "money_rush" => EventKind::MoneyRush,
            "enemy" | "swarm" | "enemy_swarm" => EventKind::EnemySwarm,
            "power" | "shower" | "power_shower" => EventKind::PowerShower,
            _ => return None,
        };
        Some(DebugEvent::Kind(kind))
    }

    /// Accepted `--event` values for the usage line.
    pub fn usage() -> &'static str {
        "all|break|moving|wrap|money|enemy|power"
    }

    /// The kind to start this cycle.
    pub fn roll(self, rng: &mut Rng) -> EventKind {
        match self {
            DebugEvent::All => EventKind::roll(rng),
            DebugEvent::Kind(k) => k,
        }
    }
}

/// A running event: starts at `start_m`, completes at `start_m + duration_m`.
#[derive(Clone, Copy, Debug)]
pub struct ActiveEvent {
    pub kind: EventKind,
    pub start_m: u32,
    pub duration_m: u32,
    /// Set once the start line has scrolled into view; the alert, chat burst and
    /// screen glow fire then, not at the roll a screen below.
    pub announced: bool,
}

impl ActiveEvent {
    /// `start_m` is where the event begins: the generation frontier at the roll,
    /// above the visible screen, where the event-themed content starts spawning.
    pub fn new(kind: EventKind, rng: &mut Rng, start_m: u32) -> Self {
        let (lo, hi) = kind.screens();
        let screens = rng.range_i32(lo, hi + 1) as u32;
        ActiveEvent {
            kind,
            start_m,
            duration_m: screens * SCREEN_M,
            announced: false,
        }
    }

    /// Height of the checkered finish line at the end of the event.
    pub fn end_m(&self) -> u32 {
        self.start_m + self.duration_m
    }

    /// 0.0 at the start, 1.0 at completion.
    pub fn progress(&self, height_m: u32) -> f32 {
        if self.duration_m == 0 {
            return 1.0;
        }
        ((height_m.saturating_sub(self.start_m)) as f32 / self.duration_m as f32).clamp(0.0, 1.0)
    }

    pub fn finished(&self, height_m: u32) -> bool {
        height_m >= self.end_m()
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
}
