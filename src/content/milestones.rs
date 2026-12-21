//! Every milestone lives in `assets/milestones.ini`, one `[[item]]` block each,
//! listed in display order. Keys: `id`, `title`, `description`, `condition`,
//! `reward_money` (0 for none) and an optional `reward_item` list (comma-separated ids).
//!
//! `condition` is one or more `stat op number` clauses joined by ` and `, e.g.
//! `run_height >= 1000 and run_stomps == 0`. Ops: `>=`, `<=`, `==`, `>`, `<`.
//! See [`Stat`] for the stat names.

use std::sync::OnceLock;

use super::ini::{self, Ini};
use crate::game::events::EventKind;

const TEXT: &str = include_str!("../../assets/milestones.ini");

/// Values a milestone condition can compare. `best_` and `total_` stats live in the
/// save (the milestones screen draws progress for them); `run_` stats only exist
/// while a finished run is being scored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    /// `best_height`: the best height ever (m), this run included.
    BestHeight,
    /// `best_combo`: the longest fresh-pad combo ever, this run included.
    BestCombo,
    /// `best_viewers`: the peak live viewer count ever, this run included.
    BestViewers,
    /// `best_hype_train`: the biggest hype-train level ever, this run included.
    BestHypeTrain,
    /// `best_superchat`: the biggest single superchat payout ever, this run included.
    BestSuperchat,
    /// `best_run_seconds`: the longest run ever (s), this run included.
    BestRunSeconds,
    /// `total_runs`: runs finished.
    TotalRuns,
    /// `total_enemies`: enemies defeated across every run.
    TotalEnemies,
    /// `total_slimes`: slimes defeated across every run.
    TotalSlimes,
    /// `total_clouds`: clouds defeated across every run.
    TotalClouds,
    /// `total_springs`: bunny springs bounced on across every run.
    TotalSprings,
    /// `total_pulls`: banner pulls ever, any banner.
    TotalPulls,
    /// `total_oshi_ten_pulls`: 10x pulls bought on the oshi banner.
    TotalOshiTenPulls,
    /// `total_shields`: shield orbs picked up, the ones that start Superstar included.
    TotalShields,
    /// `total_superstars`: Superstar activations.
    TotalSuperstars,
    /// `total_student_halos`: Student Halo pickups.
    TotalStudentHalos,
    /// `total_last_spurts`: Last Spurt boot pickups.
    TotalLastSpurts,
    /// `total_energy_drinks`: Energy Drink pickups.
    TotalEnergyDrinks,
    /// `total_goddess_halos`: Goddess Halo pickups.
    TotalGoddessHalos,
    /// `total_spikes_dodged`: landings on a pad above a spiked pad.
    TotalSpikesDodged,
    /// `total_superchat_money`: money superchats paid across every run.
    TotalSuperchatMoney,
    /// `total_chat_messages`: chat comments shown across every run.
    TotalChatMessages,
    /// `milestones_percent`: share (0..100, floored) of the other milestones
    /// completed. Milestones gated on it are left out of the count, so only a
    /// capstone can use it and it reaches 100 once everything else is done.
    MilestonesPercent,
    /// `seen_<event id>`: times that special event started.
    EventSeen(EventKind),
    /// `cleared_<event id>`: times that special event was climbed to the end.
    EventCleared(EventKind),
    /// `level_<character id>`: that character's level (1 while unowned).
    CharacterLevel(&'static str),
    /// `run_height`: height reached this run.
    RunHeight,
    /// `run_stomps`: enemies stomped this run.
    RunStomps,
    /// `run_kills`: enemies defeated this run, by any means.
    RunKills,
    /// `run_missed`: enemies that scrolled off the bottom alive this run.
    RunMissed,
    /// `run_spring_chain`: most bunny springs bounced in a row this run.
    RunSpringChain,
    /// `run_opening_combo`: the combo built from the first jump before it first broke.
    RunOpeningCombo,
    /// `run_height_before_reuse`: height reached this run before the first landing on a
    /// pad already landed on (the full run height when none was reused).
    RunHeightBeforeReuse,
}

impl Stat {
    const NAMES: [(&'static str, Stat); 30] = [
        ("best_height", Self::BestHeight),
        ("best_combo", Self::BestCombo),
        ("best_viewers", Self::BestViewers),
        ("best_hype_train", Self::BestHypeTrain),
        ("best_superchat", Self::BestSuperchat),
        ("best_run_seconds", Self::BestRunSeconds),
        ("total_runs", Self::TotalRuns),
        ("total_enemies", Self::TotalEnemies),
        ("total_slimes", Self::TotalSlimes),
        ("total_clouds", Self::TotalClouds),
        ("total_springs", Self::TotalSprings),
        ("total_pulls", Self::TotalPulls),
        ("total_oshi_ten_pulls", Self::TotalOshiTenPulls),
        ("total_shields", Self::TotalShields),
        ("total_superstars", Self::TotalSuperstars),
        ("total_student_halos", Self::TotalStudentHalos),
        ("total_last_spurts", Self::TotalLastSpurts),
        ("total_energy_drinks", Self::TotalEnergyDrinks),
        ("total_goddess_halos", Self::TotalGoddessHalos),
        ("total_spikes_dodged", Self::TotalSpikesDodged),
        ("total_superchat_money", Self::TotalSuperchatMoney),
        ("total_chat_messages", Self::TotalChatMessages),
        ("milestones_percent", Self::MilestonesPercent),
        ("run_height", Self::RunHeight),
        ("run_stomps", Self::RunStomps),
        ("run_kills", Self::RunKills),
        ("run_missed", Self::RunMissed),
        ("run_spring_chain", Self::RunSpringChain),
        ("run_opening_combo", Self::RunOpeningCombo),
        ("run_height_before_reuse", Self::RunHeightBeforeReuse),
    ];

    fn parse(name: &str) -> Option<Self> {
        if let Some(id) = name.strip_prefix("seen_") {
            return EventKind::from_id(id).map(Self::EventSeen);
        }
        if let Some(id) = name.strip_prefix("cleared_") {
            return EventKind::from_id(id).map(Self::EventCleared);
        }
        if let Some(id) = name.strip_prefix("level_") {
            return super::character(id).map(|c| Self::CharacterLevel(c.id));
        }
        Self::NAMES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|&(_, stat)| stat)
    }

    /// Whether the value only exists while a run is being scored, so the
    /// milestones screen cannot show progress toward it.
    pub fn is_per_run(self) -> bool {
        matches!(
            self,
            Self::RunHeight
                | Self::RunStomps
                | Self::RunKills
                | Self::RunMissed
                | Self::RunSpringChain
                | Self::RunOpeningCombo
                | Self::RunHeightBeforeReuse
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    Ge,
    Le,
    Eq,
    Gt,
    Lt,
}

impl Cmp {
    /// Two-character ops first so `>=` is not read as `>`.
    const SYMBOLS: [(&'static str, Cmp); 5] = [
        (">=", Cmp::Ge),
        ("<=", Cmp::Le),
        ("==", Cmp::Eq),
        (">", Cmp::Gt),
        ("<", Cmp::Lt),
    ];

    pub fn holds(self, value: u32, target: u32) -> bool {
        match self {
            Self::Ge => value >= target,
            Self::Le => value <= target,
            Self::Eq => value == target,
            Self::Gt => value > target,
            Self::Lt => value < target,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clause {
    pub stat: Stat,
    pub cmp: Cmp,
    pub target: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct AchievementDef {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// Every clause must hold.
    pub condition: &'static [Clause],
    pub reward_money: u32,
    /// Items unlocked with it, in file order; empty for money-only milestones.
    pub reward_items: &'static [&'static str],
}

/// Milestones in file order. A malformed block is reported and skipped.
pub fn all() -> &'static [AchievementDef] {
    static ALL: OnceLock<Vec<AchievementDef>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<AchievementDef> = Vec::new();
        for block in ini::parse_items(TEXT, "item") {
            match parse(&block) {
                Ok(def) if out.iter().any(|a| a.id == def.id) => {
                    eprintln!("milestones: duplicate id `{}`", def.id);
                }
                Ok(def) => out.push(def),
                Err(e) => eprintln!("milestones: {e}"),
            }
        }
        out
    })
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_owned().into_boxed_str())
}

/// Parsing runs once, behind `all()`'s `OnceLock`, so the leaks are bounded.
fn parse(ini: &Ini) -> Result<AchievementDef, String> {
    let id = ini
        .get("id")
        .filter(|v| !v.is_empty())
        .ok_or("block without an `id`")?;
    let required = |key: &str| -> Result<&str, String> {
        ini.get(key)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("{id}: missing or empty `{key}`"))
    };
    let title = required("title")?;
    let description = required("description")?;
    for s in [title, description] {
        if !s.is_ascii() {
            return Err(format!("{id}: non-ASCII value {s:?}"));
        }
    }
    let condition = parse_condition(required("condition")?).map_err(|e| format!("{id}: {e}"))?;
    let reward_money = required("reward_money")?
        .parse()
        .map_err(|_| format!("{id}: `reward_money` is not a whole number"))?;
    let reward_items: Vec<&'static str> = ini
        .get("reward_item")
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(leak)
        .collect();
    Ok(AchievementDef {
        id: leak(id),
        title: leak(title),
        description: leak(description),
        condition: Box::leak(condition.into_boxed_slice()),
        reward_money,
        reward_items: Box::leak(reward_items.into_boxed_slice()),
    })
}

fn parse_condition(text: &str) -> Result<Vec<Clause>, String> {
    text.split(" and ").map(parse_clause).collect()
}

fn parse_clause(text: &str) -> Result<Clause, String> {
    let (stat, cmp, target) = Cmp::SYMBOLS
        .iter()
        .find_map(|&(sym, cmp)| {
            let (lhs, rhs) = text.split_once(sym)?;
            Some((lhs.trim(), cmp, rhs.trim()))
        })
        .ok_or_else(|| format!("no comparison in `{}`", text.trim()))?;
    Ok(Clause {
        stat: Stat::parse(stat).ok_or_else(|| format!("unknown stat `{stat}`"))?,
        cmp,
        target: target
            .parse()
            .map_err(|_| format!("`{target}` is not a whole number"))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_in_the_file_loads() {
        let blocks = ini::parse_items(TEXT, "item").len();
        assert!(blocks > 0);
        assert_eq!(all().len(), blocks, "a block failed to load, see stderr");
    }

    #[test]
    fn parses_joined_clauses() {
        let c = parse_condition("run_height >= 1000 and run_stomps == 0").unwrap();
        assert_eq!(
            c,
            [
                Clause {
                    stat: Stat::RunHeight,
                    cmp: Cmp::Ge,
                    target: 1000
                },
                Clause {
                    stat: Stat::RunStomps,
                    cmp: Cmp::Eq,
                    target: 0
                },
            ]
        );
        let lt = parse_clause("total_pulls<5").unwrap();
        assert_eq!((lt.cmp, lt.target), (Cmp::Lt, 5));
    }

    #[test]
    fn rejects_bad_conditions() {
        assert!(parse_condition("height >= 10").is_err());
        assert!(parse_condition("best_height 10").is_err());
        assert!(parse_condition("best_height >= ten").is_err());
        assert!(parse_condition("best_height >= 10 and").is_err());
        assert!(parse_condition("cleared_bogus_event >= 1").is_err());
    }

    #[test]
    fn parses_event_stats() {
        let c = parse_clause("cleared_break_gauntlet >= 1").unwrap();
        assert_eq!(c.stat, Stat::EventCleared(EventKind::BreakGauntlet));
        let c = parse_clause("seen_money_rush >= 1").unwrap();
        assert_eq!(c.stat, Stat::EventSeen(EventKind::MoneyRush));
    }

    #[test]
    fn reward_item_takes_a_list() {
        let ini = Ini::parse(
            "id = x\ntitle = X\ndescription = D\ncondition = total_pulls >= 1\n\
             reward_money = 0\nreward_item = a_bg, b_prop\n",
        );
        let def = parse(&ini).unwrap();
        assert_eq!(def.reward_items, ["a_bg", "b_prop"]);
        assert_eq!(def.reward_money, 0);
    }

    #[test]
    fn reports_missing_keys() {
        let ini = Ini::parse("id = x\ntitle = X\ncondition = total_pulls >= 1\n");
        let err = parse(&ini).unwrap_err();
        assert!(err.contains("description"), "{err}");
    }
}
