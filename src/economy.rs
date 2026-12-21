//! Pure gacha/economy logic: per-banner pulls, the oshi banner's 10-pull 50/50
//! cycle, run payouts and achievement rewards. No SFML types; fully unit-tested.
//!
//! Achievement side effects: `pull` and `finish_run` call `check_achievements`
//! themselves and return newly granted achievements in their result types.
//! Callers may also call `check_achievements` directly.

use crate::content::milestones::Stat;
use crate::content::{self, AchievementDef, ItemDef};
use crate::game::events::{EVENT_KINDS, EventKind};
use crate::rng::Rng;
use crate::save::SaveData;

pub const SINGLE_PULL_PRICE: u32 = 100;
/// The oshi banner's discounted 10-pull. The other banners have no discount.
pub const TEN_PULL_PRICE: u32 = 900;
/// One pull on the merch or BGM banner (owner rule: flat rate, no 10x discount).
pub const MERCH_PULL_PRICE: u32 = 1000;

/// Pulls per oshi-banner cycle: the 10th of each cycle is the 50/50.
pub const OSHI_CYCLE: u32 = 10;

/// The three gacha banners. Only the oshi banner has the 50/50 cycle; every
/// banner rolls uniformly over its own pool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Banner {
    /// All gacha characters (oshis).
    Oshi,
    /// Platforms, backgrounds, hats and trails.
    Stage,
    /// All gacha BGMs.
    Bgm,
}

impl Banner {
    pub const ALL: [Banner; 3] = [Banner::Oshi, Banner::Stage, Banner::Bgm];

    /// Pulls left in the current cycle until the 50/50; `None` with no target.
    pub fn pity_countdown(self, save: &SaveData) -> Option<u32> {
        if !self.has_pity() || save.target_oshi.is_empty() {
            return None;
        }
        Some(OSHI_CYCLE - save.oshi_pity)
    }

    pub fn title(self) -> &'static str {
        match self {
            Banner::Oshi => "STANDARD OSHI BANNER",
            Banner::Stage => "MERCH BANNER",
            Banner::Bgm => "BGM BANNER",
        }
    }

    /// The 50/50 cycle and its target only exist on the oshi banner.
    pub fn has_pity(self) -> bool {
        self == Banner::Oshi
    }

    /// Only the oshi banner gives duplicates (they level the oshi up). The merch
    /// and BGM banners never repeat an owned item (owner rule, 2026-12-17).
    pub fn gives_duplicates(self) -> bool {
        self == Banner::Oshi
    }

    /// Every item shown on this banner's grid, owned ones included — except
    /// characters at the level cap (DESIGN §3.2/§3.3): they can no longer be
    /// pulled, so they are not in the oshi pool at all.
    pub fn pool(self, save: &SaveData) -> Vec<&'static ItemDef> {
        content::gacha_pool()
            .into_iter()
            .filter(|d| match self {
                Banner::Oshi => d.kind == content::ItemKind::Character && !save.is_max_level(d.id),
                Banner::Stage => matches!(
                    d.kind,
                    content::ItemKind::PlatformSkin
                        | content::ItemKind::Background
                        | content::ItemKind::Hat
                        | content::ItemKind::Trail
                ),
                Banner::Bgm => d.kind == content::ItemKind::Bgm,
            })
            .collect()
    }

    /// Items the next pull can land on: the pool minus owned items on banners
    /// without duplicates. Under force-unlock everything reads as owned and
    /// nothing is written, so those banners keep their full pool.
    pub fn pullable(self, save: &SaveData) -> Vec<&'static ItemDef> {
        let pool = self.pool(save);
        if self.gives_duplicates() || save.force_unlock {
            return pool;
        }
        pool.into_iter()
            .filter(|d| !save.is_unlocked(d.id))
            .collect()
    }

    /// Whether every one of `count` pulls has something to land on. A banner
    /// without duplicates refuses a pull bigger than what is left to win.
    pub fn can_pull(self, save: &SaveData, count: u32) -> bool {
        let left = self.pullable(save).len();
        left > 0 && (self.gives_duplicates() || count as usize <= left)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunStats {
    pub height_m: u32,
    /// Money paid by superchats during the run (DESIGN §7.3.1) — the only way
    /// to gain money in a run.
    pub superchat_money: u32,
    /// Superchats landed this run.
    pub superchats: u32,
    /// Largest single superchat payout this run.
    pub top_superchat: u32,
    /// Chat comments shown this run, superchats included.
    pub chat_messages: u32,
    pub enemies_defeated: u32,
    pub slimes_defeated: u32,
    pub clouds_defeated: u32,
    /// Enemies popped by landing on them.
    pub enemies_stomped: u32,
    /// Enemies that scrolled off the bottom alive (not knocked away by a shield).
    pub enemies_missed: u32,
    pub springs_hit: u32,
    /// Most bunny springs bounced in a row.
    pub max_spring_chain: u32,
    /// The combo built from the first jump, up to its first break.
    pub opening_combo: u32,
    /// Height (m) reached before the first enemy was defeated; the full run
    /// height when no enemy was defeated.
    pub height_before_first_kill: u32,
    /// Height (m) reached before the first enemy scrolled off alive; the full
    /// run height when none escaped.
    pub height_before_first_miss: u32,
    /// Height (m) reached before the first landing on a pad already landed on; the full
    /// run height when none was reused.
    pub height_before_first_reuse: u32,
    pub peak_viewers: u32,
    pub shields: u32,
    pub superstars: u32,
    pub student_halos: u32,
    pub last_spurts: u32,
    pub energy_drinks: u32,
    pub goddess_halos: u32,
    /// Landings on a pad above a spiked pad (Stage 2+).
    pub spikes_dodged: u32,
    /// Special events started, indexed by `EventKind::index`.
    pub events_seen: [u32; EVENT_KINDS.len()],
    /// Special events climbed to the end, indexed by `EventKind::index`.
    pub events_cleared: [u32; EVENT_KINDS.len()],
    /// Whole seconds the run lasted.
    pub run_seconds: u32,
    /// Longest fresh-pad combo reached this run.
    pub max_combo: u32,
    /// Biggest hype-train level reached this run (DESIGN §7.3.1).
    pub max_hype_train: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PullResult {
    pub item_id: &'static str,
    pub is_new: bool,
    /// `Some(new_level)` when this pull was a duplicate character (DESIGN §3.3).
    pub level_up: Option<u32>,
    /// Hat id unlocked by this pull because its oshi reached
    /// `content::SIGNATURE_COPIES` copies.
    pub signature_unlocked: Option<&'static str>,
    /// Track unlocked by this pull completing its `Source::Owns` oshi set.
    pub set_unlocked: Option<&'static str>,
    /// `Some(won)` only on the oshi banner's 10th pull of a cycle.
    pub fifty_fifty: Option<bool>,
    /// Target delivered by the post-loss guarantee rather than a won 50/50.
    pub guaranteed: bool,
}

#[derive(Clone, Debug)]
pub struct RunReward {
    pub money: u32,
    pub new_best: bool,
    /// `max_combo` beat the saved best combo.
    pub combo_pb: bool,
    /// `max_hype_train` beat the saved best hype train.
    pub hype_train_pb: bool,
    pub achievements: Vec<&'static AchievementDef>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopError {
    NotForSale,
    CantAfford,
}

/// Grant an item, or handle a duplicate: characters gain a level (DESIGN §3.3),
/// everything else is just a duplicate. Returns (is_new, level_up).
fn grant(save: &mut SaveData, def: &ItemDef) -> (bool, Option<u32>) {
    if save.unlock(def.id) {
        return (true, None);
    }
    if def.kind == content::ItemKind::Character {
        let level_up = save.level_up_character(def.id);
        return (false, level_up);
    }
    (false, None)
}

/// A character that just hit the level cap can no longer be pulled, so it also
/// stops being the pity target (DESIGN §3.2): clear the target and any pending
/// guarantee.
fn clear_target_if_maxed(save: &mut SaveData, id: &str) {
    if save.is_max_level(id) && save.target_oshi == id {
        save.target_oshi.clear();
        save.guaranteed_target = false;
    }
}

/// The oshi banner's 10th-pull 50/50: the target on a win or while guaranteed,
/// else a uniform other oshi (which sets the guarantee for the next cycle's
/// 10th). Returns (item, won, guaranteed).
fn pick_50_50(
    save: &mut SaveData,
    rng: &mut Rng,
    pool: &[&'static ItemDef],
) -> (&'static ItemDef, bool, bool) {
    let target = pool.iter().find(|d| d.id == save.target_oshi).copied();
    if save.guaranteed_target {
        save.guaranteed_target = false;
        if let Some(def) = target {
            return (def, true, true);
        }
        return (*rng.pick(pool), true, true);
    }
    if let Some(def) = target
        && rng.chance(0.5)
    {
        return (def, true, false);
    }
    save.guaranteed_target = true;
    let others: Vec<&'static ItemDef> = pool
        .iter()
        .copied()
        .filter(|d| d.id != save.target_oshi)
        .collect();
    if others.is_empty() {
        return (*rng.pick(pool), false, false);
    }
    (*rng.pick(&others), false, false)
}

/// One pull. The oshi banner's counter advances on every pull and the 10th of
/// each cycle is the 50/50, but only while a pity target is set: with no
/// target every pull is plain random and the counter is frozen. Other banners
/// roll uniformly over what is still unowned.
fn do_pull(save: &mut SaveData, rng: &mut Rng, banner: Banner, result: &mut PullResult) {
    save.total_pulls += 1;
    let def = if banner.has_pity() && !save.target_oshi.is_empty() {
        save.oshi_pity = (save.oshi_pity + 1) % OSHI_CYCLE;
        if save.oshi_pity == 0 {
            let pool = banner.pullable(save);
            let (def, won, guaranteed) = pick_50_50(save, rng, &pool);
            result.fifty_fifty = Some(won);
            result.guaranteed = guaranteed;
            def
        } else {
            *rng.pick(&banner.pullable(save))
        }
    } else {
        *rng.pick(&banner.pullable(save))
    };
    let (is_new, level_up) = grant(save, def);
    result.item_id = def.id;
    result.is_new = is_new;
    result.level_up = level_up;
    result.signature_unlocked = if level_up == Some(content::SIGNATURE_COPIES) {
        save.grant_signature_item(def.id)
    } else {
        None
    };
    if is_new && def.kind == content::ItemKind::Character {
        result.set_unlocked = save.grant_owned_set_unlocks();
    }
    clear_target_if_maxed(save, def.id);
}

/// Pull sizes offered on a banner: the oshi banner has 1x and a discounted 10x, the
/// merch and BGM banners 1x, 5x and 10x at the flat single-pull rate (owner rule).
pub fn pull_counts(banner: Banner) -> &'static [u32] {
    match banner {
        Banner::Oshi => &[1, 10],
        Banner::Stage | Banner::Bgm => &[1, 5, 10],
    }
}

/// Price of `count` pulls on `banner`, or `None` if that size isn't offered there.
pub fn pull_price(banner: Banner, count: u32) -> Option<u32> {
    if !pull_counts(banner).contains(&count) {
        return None;
    }
    Some(match (banner, count) {
        (Banner::Oshi, 10) => TEN_PULL_PRICE,
        (Banner::Oshi, _) => SINGLE_PULL_PRICE * count,
        _ => MERCH_PULL_PRICE * count,
    })
}

/// Perform `count` pulls on a banner (a size from [`pull_counts`]), charging money up
/// front. Calls `check_achievements` (Gacha Addict).
pub fn pull(
    save: &mut SaveData,
    rng: &mut Rng,
    banner: Banner,
    count: u32,
) -> Result<Vec<PullResult>, ShopError> {
    let Some(cost) = pull_price(banner, count) else {
        return Err(ShopError::NotForSale);
    };
    // Nothing (or not enough) left to pull on this banner: refuse before
    // charging (DESIGN §3.2).
    if !banner.can_pull(save, count) {
        return Err(ShopError::NotForSale);
    }
    if !save.spend(cost) {
        return Err(ShopError::CantAfford);
    }
    if banner == Banner::Oshi && count == 10 {
        save.total_oshi_ten_pulls += 1;
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let mut r = PullResult {
            item_id: "",
            is_new: false,
            level_up: None,
            signature_unlocked: None,
            set_unlocked: None,
            fifty_fifty: None,
            guaranteed: false,
        };
        do_pull(save, rng, banner, &mut r);
        out.push(r);
    }
    check_achievements(save, None);
    Ok(out)
}

/// Run payout: superchat money only (owner rule: superchats are the only way
/// to gain money in a run — no height, enemy or time payout).
pub fn run_payout(stats: &RunStats) -> u32 {
    stats.superchat_money
}

/// Unlock every registry track that this achievement grants. Registry tracks
/// are always BGMs, so this writes `unlocked_bgms` directly; going through
/// `SaveData::unlock` would need the global registry installed, and the pure
/// helper is also used by tests with a freshly built registry.
pub(crate) fn grant_tracks_for(
    save: &mut SaveData,
    reg: &content::tracks::Registry,
    achievement_id: &str,
) -> usize {
    if save.force_unlock {
        return 0;
    }
    let mut newly = 0;
    for id in reg.achievement_ids(achievement_id) {
        if save.unlocked_bgms.iter().any(|u| u == id) {
            continue;
        }
        save.unlocked_bgms.push(id.to_owned());
        newly += 1;
    }
    newly
}

/// Grant every registry track whose unlock achievement is already earned but
/// whose id never made it into the save (first launch after a MIDI update).
/// Returns how many were newly unlocked.
pub fn grant_registry_achievement_tracks(save: &mut SaveData) -> usize {
    content::tracks::registry().map_or(0, |reg| grant_achievement_tracks(save, reg))
}

/// Registry-driven half of [`grant_registry_achievement_tracks`], split out so
/// tests can pass a freshly built registry instead of the global one.
pub(crate) fn grant_achievement_tracks(
    save: &mut SaveData,
    reg: &content::tracks::Registry,
) -> usize {
    let mut granted = 0;
    for a in content::achievements() {
        if !save.unlocked_achievements.iter().any(|id| id == a.id) {
            continue;
        }
        granted += grant_tracks_for(save, reg, a.id);
    }
    granted
}

/// Give saves the item rewards of milestones they already completed before those
/// rewards existed (DESIGN-BACKGROUNDS §2). Money are never re-paid.
/// Returns how many items were newly unlocked.
pub fn grant_missing_achievement_items(save: &mut SaveData) -> usize {
    let mut granted = 0;
    for a in content::achievements() {
        if !save.unlocked_achievements.iter().any(|id| id == a.id) {
            continue;
        }
        for item_id in a.reward_items {
            if save.unlock(item_id) {
                granted += 1;
            }
        }
    }
    granted
}

/// Award run money, update cumulative/best stats, then grant achievements.
pub fn finish_run(save: &mut SaveData, stats: &RunStats) -> RunReward {
    let money = run_payout(stats);
    save.earn(money);
    save.total_runs += 1;
    save.total_enemies_defeated += stats.enemies_defeated;
    save.total_slimes_defeated += stats.slimes_defeated;
    save.total_clouds_defeated += stats.clouds_defeated;
    save.total_springs_hit += stats.springs_hit;
    save.total_shields += stats.shields;
    save.total_superstars += stats.superstars;
    save.total_student_halos += stats.student_halos;
    save.total_last_spurts += stats.last_spurts;
    save.total_energy_drinks += stats.energy_drinks;
    save.total_goddess_halos += stats.goddess_halos;
    save.total_spikes_dodged += stats.spikes_dodged;
    save.total_superchat_money += stats.superchat_money;
    save.total_chat_messages += stats.chat_messages;
    save.best_viewers = save.best_viewers.max(stats.peak_viewers);
    save.best_superchat = save.best_superchat.max(stats.top_superchat);
    save.best_run_seconds = save.best_run_seconds.max(stats.run_seconds);
    save.best_opening_combo = save.best_opening_combo.max(stats.opening_combo);
    save.best_spring_chain = save.best_spring_chain.max(stats.max_spring_chain);
    save.best_height_before_kill = save
        .best_height_before_kill
        .max(stats.height_before_first_kill);
    save.best_height_before_miss = save
        .best_height_before_miss
        .max(stats.height_before_first_miss);
    save.best_height_before_reuse = save
        .best_height_before_reuse
        .max(stats.height_before_first_reuse);
    for kind in EVENT_KINDS {
        let i = kind.index();
        for (tally, n) in [
            (&mut save.events_seen, stats.events_seen[i]),
            (&mut save.events_cleared, stats.events_cleared[i]),
        ] {
            if n > 0 {
                *tally.entry(kind.id().to_owned()).or_default() += n;
            }
        }
    }
    let new_best = stats.height_m > save.best_height_m;
    if new_best {
        save.best_height_m = stats.height_m;
    }
    let combo_pb = stats.max_combo > save.best_combo;
    if combo_pb {
        save.best_combo = stats.max_combo;
    }
    let hype_train_pb = stats.max_hype_train > save.best_hype_train;
    if hype_train_pb {
        save.best_hype_train = stats.max_hype_train;
    }
    let achievements = check_achievements(save, Some(stats));
    RunReward {
        money,
        new_best,
        combo_pb,
        hype_train_pb,
        achievements,
    }
}

/// The value of `stat` to compare against, `None` when it needs a run and
/// `stats` is absent. Cumulative totals are read from the save (finish_run
/// folds the run's stats into them before calling).
pub fn stat_value(stat: Stat, save: &SaveData, stats: Option<&RunStats>) -> Option<u32> {
    Some(match stat {
        Stat::BestHeight => stats.map_or(0, |s| s.height_m).max(save.best_height_m),
        Stat::BestCombo => stats.map_or(0, |s| s.max_combo).max(save.best_combo),
        Stat::BestViewers => stats.map_or(0, |s| s.peak_viewers).max(save.best_viewers),
        Stat::BestHypeTrain => stats
            .map_or(0, |s| s.max_hype_train)
            .max(save.best_hype_train),
        Stat::BestSuperchat => stats
            .map_or(0, |s| s.top_superchat)
            .max(save.best_superchat),
        Stat::BestRunSeconds => stats
            .map_or(0, |s| s.run_seconds)
            .max(save.best_run_seconds),
        Stat::TotalRuns => save.total_runs,
        Stat::TotalEnemies => save.total_enemies_defeated,
        Stat::TotalSlimes => save.total_slimes_defeated,
        Stat::TotalClouds => save.total_clouds_defeated,
        Stat::TotalSprings => save.total_springs_hit,
        Stat::TotalPulls => save.total_pulls,
        Stat::TotalOshiTenPulls => save.total_oshi_ten_pulls,
        Stat::TotalShields => save.total_shields,
        Stat::TotalSuperstars => save.total_superstars,
        Stat::TotalStudentHalos => save.total_student_halos,
        Stat::TotalLastSpurts => save.total_last_spurts,
        Stat::TotalEnergyDrinks => save.total_energy_drinks,
        Stat::TotalGoddessHalos => save.total_goddess_halos,
        Stat::TotalSpikesDodged => save.total_spikes_dodged,
        Stat::TotalSuperchatMoney => save.total_superchat_money,
        Stat::TotalChatMessages => save.total_chat_messages,
        Stat::MilestonesPercent => milestones_percent(save),
        Stat::EventSeen(kind) => event_tally(&save.events_seen, kind),
        Stat::CharacterLevel(id) => save.character_level(id),
        Stat::EventCleared(kind) => event_tally(&save.events_cleared, kind),
        Stat::RunHeight => stats?.height_m,
        Stat::RunStomps => stats?.enemies_stomped,
        Stat::RunKills => stats?.enemies_defeated,
        Stat::RunMissed => stats?.enemies_missed,
        Stat::RunSpringChain => stats?.max_spring_chain,
        Stat::RunOpeningCombo => stats?.opening_combo,
        Stat::RunHeightBeforeReuse => stats?.height_before_first_reuse,
    })
}

/// Share of the milestones that do not themselves depend on this stat.
fn milestones_percent(save: &SaveData) -> u32 {
    let counted = content::achievements().iter().filter(|a| {
        a.condition
            .iter()
            .all(|c| c.stat != Stat::MilestonesPercent)
    });
    let (mut done, mut total) = (0u32, 0u32);
    for a in counted {
        total += 1;
        if save.unlocked_achievements.iter().any(|id| id == a.id) {
            done += 1;
        }
    }
    (done * 100).checked_div(total).unwrap_or(100)
}

fn event_tally(tally: &std::collections::BTreeMap<String, u32>, kind: EventKind) -> u32 {
    tally.get(kind.id()).copied().unwrap_or(0)
}

fn meets(a: &AchievementDef, save: &SaveData, stats: Option<&RunStats>) -> bool {
    a.condition
        .iter()
        .all(|c| stat_value(c.stat, save, stats).is_some_and(|v| c.cmp.holds(v, c.target)))
}

/// Grant every newly met achievement once (money + item unlock), returning
/// them in table order. Safe to call at any time; already unlocked ones are
/// skipped.
pub fn check_achievements(
    save: &mut SaveData,
    stats: Option<&RunStats>,
) -> Vec<&'static AchievementDef> {
    let mut granted = Vec::new();
    // `milestones_percent` changes as milestones unlock, so scan again until a
    // pass grants nothing: the capstone then fires on the run that finishes the set.
    loop {
        let before = granted.len();
        for a in content::achievements() {
            if save.unlocked_achievements.iter().any(|id| id == a.id) {
                continue;
            }
            if meets(a, save, stats) {
                save.unlocked_achievements.push(a.id.to_string());
                save.earn(a.reward_money);
                for item_id in a.reward_items {
                    save.unlock(item_id);
                }
                if let Some(reg) = content::tracks::registry() {
                    grant_tracks_for(save, reg, a.id);
                }
                granted.push(a);
            }
        }
        if granted.len() == before {
            return granted;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Source;

    fn rich_save(money: u32) -> SaveData {
        SaveData {
            money,
            ..SaveData::default()
        }
    }

    /// A save whose milestones are all done, so their payouts never blur a price check.
    fn veteran_save(money: u32) -> SaveData {
        SaveData {
            money,
            unlocked_achievements: content::achievements()
                .iter()
                .map(|a| a.id.to_owned())
                .collect(),
            ..SaveData::default()
        }
    }

    fn stats(height: u32) -> RunStats {
        RunStats {
            height_m: height,
            ..RunStats::default()
        }
    }

    fn oshi(save: &mut SaveData, rng: &mut Rng, count: u32) -> Vec<PullResult> {
        pull(save, rng, Banner::Oshi, count).unwrap()
    }

    fn four_star_target() -> String {
        "twin_wan".to_string()
    }

    #[test]
    fn only_the_oshi_banner_discounts_ten_pulls() {
        assert_eq!(pull_counts(Banner::Oshi), &[1, 10]);
        assert_eq!(pull_price(Banner::Oshi, 10), Some(900));
        assert_eq!(pull_price(Banner::Oshi, 5), None);
        for banner in [Banner::Stage, Banner::Bgm] {
            assert_eq!(pull_counts(banner), &[1, 5, 10]);
            assert_eq!(pull_price(banner, 1), Some(1000));
            assert_eq!(pull_price(banner, 5), Some(5000));
            assert_eq!(pull_price(banner, 10), Some(10_000));
        }
        let mut save = veteran_save(5000);
        let mut rng = Rng::new(1);
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Stage, 5).unwrap().len(),
            5
        );
        assert_eq!(save.money(), 0);
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 5),
            Err(ShopError::NotForSale)
        );
    }

    #[test]
    fn max_combo_pb_is_tracked_across_runs() {
        let mut save = SaveData::default();
        let run = |max_combo| RunStats {
            max_combo,
            ..RunStats::default()
        };
        assert!(finish_run(&mut save, &run(42)).combo_pb);
        assert_eq!(save.best_combo, 42);
        assert!(
            !finish_run(&mut save, &run(42)).combo_pb,
            "a tie is not a PB"
        );
        assert!(!finish_run(&mut save, &run(10)).combo_pb);
        assert!(
            finish_run(&mut save, &run(150)).combo_pb,
            "the combo goes past 100"
        );
        assert_eq!(save.best_combo, 150);
    }

    #[test]
    fn max_hype_train_pb_is_tracked_across_runs() {
        let mut save = SaveData::default();
        let run = |max_hype_train| RunStats {
            max_hype_train,
            ..RunStats::default()
        };
        assert!(finish_run(&mut save, &run(5)).hype_train_pb);
        assert_eq!(save.best_hype_train, 5);
        assert!(
            !finish_run(&mut save, &run(5)).hype_train_pb,
            "a tie is not a PB"
        );
        assert!(!finish_run(&mut save, &run(2)).hype_train_pb);
        assert!(
            finish_run(&mut save, &run(9)).hype_train_pb,
            "the train caps at 9"
        );
        assert_eq!(save.best_hype_train, 9);
    }

    #[test]
    fn every_tenth_oshi_pull_is_the_fifty_fifty() {
        let mut save = rich_save(10_000);
        save.target_oshi = four_star_target();
        let mut rng = Rng::new(5);
        for i in 0..9 {
            let out = oshi(&mut save, &mut rng, 1);
            assert_eq!(out[0].fifty_fifty, None, "pull {}", i + 1);
            assert_eq!(save.oshi_pity, i + 1);
        }
        let out = oshi(&mut save, &mut rng, 1);
        assert!(out[0].fifty_fifty.is_some(), "the 10th pull is the 50/50");
        assert_eq!(save.oshi_pity, 0, "counter resets after the 10th pull");
    }

    #[test]
    fn a_ten_pull_counts_like_ten_singles() {
        let mut save = rich_save(10_000);
        save.target_oshi = four_star_target();
        let mut rng = Rng::new(77);
        let batch = oshi(&mut save, &mut rng, 10);
        for (i, r) in batch.iter().enumerate() {
            assert_eq!(r.fifty_fifty.is_some(), i == 9, "card {i}");
        }
        assert_eq!(save.oshi_pity, 0);

        // A cycle already 4 pulls in: the 50/50 lands on the 6th card.
        let mut save = rich_save(10_000);
        save.target_oshi = four_star_target();
        let mut rng = Rng::new(78);
        oshi(&mut save, &mut rng, 1);
        oshi(&mut save, &mut rng, 1);
        oshi(&mut save, &mut rng, 1);
        oshi(&mut save, &mut rng, 1);
        let batch = oshi(&mut save, &mut rng, 10);
        let at: Vec<usize> = batch
            .iter()
            .enumerate()
            .filter(|(_, r)| r.fifty_fifty.is_some())
            .map(|(i, _)| i)
            .collect();
        assert_eq!(at, vec![5]);
        assert_eq!(save.oshi_pity, 4);
    }

    #[test]
    fn lost_fifty_fifty_guarantees_the_next_tenth() {
        let (mut won, mut lost) = (false, false);
        for seed in 0..400u64 {
            let mut save = rich_save(10_000);
            save.target_oshi = four_star_target();
            save.oshi_pity = OSHI_CYCLE - 1;
            let mut rng = Rng::new(seed);
            let out = oshi(&mut save, &mut rng, 1);
            assert_eq!(save.oshi_pity, 0);
            match out[0].fifty_fifty {
                Some(true) => {
                    won = true;
                    assert_eq!(out[0].item_id, "twin_wan");
                    assert!(!out[0].guaranteed);
                    assert!(!save.guaranteed_target);
                }
                Some(false) => {
                    lost = true;
                    assert_ne!(out[0].item_id, "twin_wan");
                    assert!(save.guaranteed_target, "a loss sets the guarantee");
                    for _ in 0..9 {
                        oshi(&mut save, &mut rng, 1);
                    }
                    let out = oshi(&mut save, &mut rng, 1);
                    assert_eq!(out[0].item_id, "twin_wan");
                    assert_eq!(out[0].fifty_fifty, Some(true));
                    assert!(out[0].guaranteed, "guarantee must be reported");
                    assert!(!save.guaranteed_target);
                }
                None => panic!("the 10th pull must report a 50/50"),
            }
            if won && lost {
                break;
            }
        }
        assert!(won && lost, "expected both outcomes across seeds");
    }

    #[test]
    fn no_target_freezes_the_counter_and_never_rolls_a_fifty_fifty() {
        let mut save = rich_save(100 * 1000);
        assert!(save.target_oshi.is_empty(), "fresh saves have no target");
        let mut rng = Rng::new(404);
        for _ in 0..45 {
            let out = oshi(&mut save, &mut rng, 1);
            assert_eq!(out[0].fifty_fifty, None);
            assert!(!out[0].guaranteed);
        }
        assert_eq!(save.oshi_pity, 0, "the counter neither advances nor resets");

        // A frozen counter (and a stale guarantee) survive target-less pulls.
        save.oshi_pity = 4;
        save.guaranteed_target = true;
        for _ in 0..20 {
            let out = oshi(&mut save, &mut rng, 1);
            assert_eq!(out[0].fifty_fifty, None);
        }
        assert_eq!(save.oshi_pity, 4);
        assert!(save.guaranteed_target);
    }

    #[test]
    fn setting_and_clearing_the_target_keeps_the_count() {
        let mut save = rich_save(100 * 1000);
        let mut rng = Rng::new(405);
        // No target: nothing accumulates.
        oshi(&mut save, &mut rng, 1);
        assert_eq!(save.oshi_pity, 0);

        save.target_oshi = "racco".to_string();
        oshi(&mut save, &mut rng, 1);
        oshi(&mut save, &mut rng, 1);
        assert_eq!(save.oshi_pity, 2);

        // Switching targets keeps the count (no reset).
        save.target_oshi = "twin_wan".to_string();
        oshi(&mut save, &mut rng, 1);
        assert_eq!(save.oshi_pity, 3);

        // Clearing freezes it; the count resumes from where it stopped.
        save.target_oshi.clear();
        for _ in 0..5 {
            oshi(&mut save, &mut rng, 1);
        }
        assert_eq!(save.oshi_pity, 3);
        save.target_oshi = "twin_wan".to_string();
        let out = oshi(&mut save, &mut rng, 1);
        assert_eq!(save.oshi_pity, 4);
        assert_eq!(out[0].fifty_fifty, None);
    }

    #[test]
    fn pity_countdown_reports_the_next_fifty_fifty() {
        let mut save = SaveData::default();
        assert_eq!(Banner::Oshi.pity_countdown(&save), None);
        assert_eq!(Banner::Stage.pity_countdown(&save), None);
        save.target_oshi = "racco".to_string();
        assert_eq!(Banner::Oshi.pity_countdown(&save), Some(10));
        save.oshi_pity = 6;
        assert_eq!(Banner::Oshi.pity_countdown(&save), Some(4));
        assert_eq!(Banner::Bgm.pity_countdown(&save), None);
    }

    #[test]
    fn oshi_banner_rolls_uniformly() {
        // Rolls 1-9 of each cycle are uniform over every oshi, average included.
        // force-unlock keeps the pool from shrinking as oshi hit the level cap.
        let mut save = rich_save(SINGLE_PULL_PRICE * 30_000);
        save.force_unlock = true;
        let pool = Banner::Oshi.pool(&save);
        save.target_oshi = four_star_target();
        let mut rng = Rng::new(0xB0B0_1234);
        let mut counts: std::collections::HashMap<&str, u32> =
            pool.iter().map(|d| (d.id, 0)).collect();
        let mut rolls = 0u32;
        for _ in 0..30_000 {
            let out = oshi(&mut save, &mut rng, 1);
            if out[0].fifty_fifty.is_some() {
                continue;
            }
            *counts.get_mut(out[0].item_id).expect("on-banner pull") += 1;
            rolls += 1;
        }
        let expected = rolls as f32 / pool.len() as f32;
        for (id, &n) in &counts {
            let ratio = n as f32 / expected;
            assert!(
                (0.88..1.12).contains(&ratio),
                "{id} rolled {n} times ({ratio:.2}x)"
            );
        }
    }

    #[test]
    fn stage_and_bgm_banners_roll_uniformly() {
        for banner in [Banner::Stage, Banner::Bgm] {
            let pool = banner.pool(&SaveData::default());
            let mut counts: std::collections::HashMap<&str, u32> =
                pool.iter().map(|d| (d.id, 0)).collect();
            let n = 12_000u64;
            for seed in 0..n {
                let mut save = rich_save(MERCH_PULL_PRICE);
                let out = pull(&mut save, &mut Rng::new(seed), banner, 1).unwrap();
                assert_eq!(out[0].fifty_fifty, None);
                assert!(!out[0].guaranteed);
                *counts.get_mut(out[0].item_id).expect("on-banner pull") += 1;
            }
            let expected = n as f32 / pool.len() as f32;
            for (id, &c) in &counts {
                let ratio = c as f32 / expected;
                assert!(
                    (0.8..1.2).contains(&ratio),
                    "{banner:?} {id}: {c} times ({ratio:.2}x)"
                );
            }
        }
    }

    #[test]
    fn stage_and_bgm_banners_never_give_duplicates() {
        for banner in [Banner::Stage, Banner::Bgm] {
            let size = banner.pool(&SaveData::default()).len();
            let mut save = veteran_save(MERCH_PULL_PRICE * size as u32);
            let mut rng = Rng::new(0xFEED_1234);
            let mut seen = std::collections::HashSet::new();
            while banner.can_pull(&save, 1) {
                let out = pull(&mut save, &mut rng, banner, 1).unwrap();
                assert!(out[0].is_new, "{banner:?} repeated {}", out[0].item_id);
                assert!(seen.insert(out[0].item_id));
            }
            assert_eq!(seen.len(), size, "{banner:?}: every item won once");
            assert!(banner.pullable(&save).is_empty());
            assert_eq!(save.money, 0);
            assert_eq!(
                pull(&mut save, &mut rng, banner, 1),
                Err(ShopError::NotForSale)
            );
            assert_eq!(save.total_pulls, size as u32);
            assert_eq!(save.oshi_pity, 0);
            assert!(!save.guaranteed_target);
        }
    }

    #[test]
    fn a_pull_bigger_than_what_is_left_is_refused_without_charging() {
        let mut save = veteran_save(MERCH_PULL_PRICE * 10);
        let pool = Banner::Stage.pool(&save);
        for d in &pool[3..] {
            save.unlock(d.id);
        }
        assert!(Banner::Stage.can_pull(&save, 1));
        assert!(!Banner::Stage.can_pull(&save, 5));
        let mut rng = Rng::new(2);
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Stage, 5),
            Err(ShopError::NotForSale)
        );
        assert_eq!(save.money, MERCH_PULL_PRICE * 10);
        assert_eq!(save.total_pulls, 0);

        // A ten-pull with exactly ten left wins all ten, no repeats.
        let mut save = rich_save(MERCH_PULL_PRICE * 10);
        for d in &pool[10..] {
            save.unlock(d.id);
        }
        let out = pull(&mut save, &mut rng, Banner::Stage, 10).unwrap();
        assert!(out.iter().all(|r| r.is_new));
        assert!(!Banner::Stage.can_pull(&save, 1));
    }

    #[test]
    fn force_unlock_keeps_the_no_duplicate_banners_pullable() {
        let save = SaveData {
            force_unlock: true,
            ..SaveData::default()
        };
        for banner in [Banner::Stage, Banner::Bgm] {
            assert_eq!(banner.pullable(&save).len(), banner.pool(&save).len());
            assert!(banner.can_pull(&save, 1));
        }
    }

    #[test]
    fn force_unlock_pull_never_charges_stored_money() {
        let mut save = rich_save(49);
        save.force_unlock = true;
        let mut rng = Rng::new(1);
        let results =
            pull(&mut save, &mut rng, Banner::Oshi, 10).expect("afford under full unlock");
        assert_eq!(results.len(), 10);
        assert_eq!(save.money(), crate::save::FORCE_UNLOCK_MONEY);
        assert_eq!(save.money, 49, "stored balance untouched by pulls");
        // Run payout and achievement rewards don't change it either.
        let stats = RunStats {
            superchat_money: 500,
            ..RunStats::default()
        };
        finish_run(&mut save, &stats);
        assert_eq!(save.money, 49);
        assert_eq!(save.money(), crate::save::FORCE_UNLOCK_MONEY);
    }

    #[test]
    fn pull_prices_and_poor_players() {
        assert_eq!((SINGLE_PULL_PRICE, TEN_PULL_PRICE), (100, 900));
        let mut save = veteran_save(99);
        let mut rng = Rng::new(1);
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 1),
            Err(ShopError::CantAfford)
        );
        assert_eq!(save.money, 99);
        assert_eq!(save.total_pulls, 0);
        save.money = 899;
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 10),
            Err(ShopError::CantAfford)
        );
        assert_eq!(save.money, 899);
        save.money = 1000;
        pull(&mut save, &mut rng, Banner::Oshi, 1).unwrap();
        assert_eq!(save.money, 900);
        pull(&mut save, &mut rng, Banner::Oshi, 10).unwrap();
        assert_eq!(save.money, 0);
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 3),
            Err(ShopError::NotForSale)
        );
    }

    #[test]
    fn cosmetic_dupes_give_nothing() {
        let mut save = SaveData::default();
        let def = content::item("cardboard_crown").unwrap();
        assert_eq!(grant(&mut save, def), (true, None));
        // A duplicate cosmetic is just a duplicate: no levels, no payout.
        assert_eq!(grant(&mut save, def), (false, None));
    }

    #[test]
    fn character_dupes_level_up() {
        let mut save = SaveData::default();
        let a = content::item("racco").unwrap();
        let s = content::item("twin_wan").unwrap();
        assert_eq!(grant(&mut save, a), (true, None));
        assert_eq!(grant(&mut save, a), (false, Some(2)));
        assert_eq!(grant(&mut save, s), (true, None));
        assert_eq!(grant(&mut save, s), (false, Some(2)));
        assert_eq!(save.character_level("racco"), 2);
        assert_eq!(save.character_level("twin_wan"), 2);
        // Level caps at MAX_CHARACTER_LEVEL.
        for _ in 0..10 {
            grant(&mut save, a);
        }
        assert_eq!(save.character_level("racco"), content::MAX_CHARACTER_LEVEL);
        assert_eq!(grant(&mut save, a), (false, None));
    }

    #[test]
    fn maxed_oshis_leave_the_banner_pool() {
        let mut save = SaveData::default();
        save.unlock("twin_wan");
        while save.level_up_character("twin_wan").is_some() {}
        assert!(save.is_max_level("twin_wan"));
        let full = Banner::Oshi.pool(&SaveData::default());
        let pool = Banner::Oshi.pool(&save);
        assert!(full.iter().any(|d| d.id == "twin_wan"));
        assert!(pool.iter().all(|d| d.id != "twin_wan"));
        assert_eq!(pool.len(), full.len() - 1);
        // Only the oshi banner filters; the merch and BGM pools are untouched.
        let fresh = SaveData::default();
        assert_eq!(
            Banner::Stage.pool(&save).len(),
            Banner::Stage.pool(&fresh).len()
        );
        assert_eq!(
            Banner::Bgm.pool(&save).len(),
            Banner::Bgm.pool(&fresh).len()
        );
        // Under force-unlock nothing reads as maxed, so the pool stays full.
        let fu = SaveData {
            force_unlock: true,
            ..SaveData::default()
        };
        assert_eq!(Banner::Oshi.pool(&fu).len(), full.len());
    }

    #[test]
    fn an_empty_oshi_pool_refuses_pulls_without_charging() {
        let mut save = rich_save(SINGLE_PULL_PRICE * 10);
        for d in content::gacha_pool() {
            if d.kind == content::ItemKind::Character {
                save.unlock(d.id);
                while save.level_up_character(d.id).is_some() {}
            }
        }
        assert!(Banner::Oshi.pool(&save).is_empty());
        let money = save.money;
        let mut rng = Rng::new(1);
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 1),
            Err(ShopError::NotForSale)
        );
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 10),
            Err(ShopError::NotForSale)
        );
        assert_eq!(save.money, money, "no charge when nothing is left to pull");
        assert_eq!(save.total_pulls, 0);
    }

    #[test]
    fn maxing_the_pity_target_clears_the_target() {
        let mut save = SaveData::default();
        save.unlock("racco");
        save.target_oshi = "racco".into();
        save.guaranteed_target = true;
        while save.level_up_character("racco").is_some() {}
        clear_target_if_maxed(&mut save, "racco");
        assert_eq!(save.target_oshi, "");
        assert!(!save.guaranteed_target);
        // A different maxed character leaves the target alone.
        let mut save = SaveData::default();
        save.unlock("racco");
        save.unlock("twin_wan");
        while save.level_up_character("twin_wan").is_some() {}
        save.target_oshi = "racco".into();
        clear_target_if_maxed(&mut save, "twin_wan");
        assert_eq!(save.target_oshi, "racco");
    }

    #[test]
    fn signature_items_stay_off_every_banner() {
        let everything: Vec<&str> = Banner::ALL
            .iter()
            .flat_map(|b| b.pool(&SaveData::default()))
            .map(|d| d.id)
            .collect();
        for (hat, _) in content::SIGNATURE_ITEMS {
            assert!(
                everything.iter().all(|id| *id != *hat),
                "{hat} must not be pullable"
            );
        }
    }

    #[test]
    fn the_fifth_copy_unlocks_the_signature_item() {
        // Single pulls: the copy that raises twin_wan to 5 unlocks the X Clip,
        // and no earlier copy does.
        let mut save = rich_save(100_000);
        let mut rng = Rng::new(7);
        let mut copies = 0;
        let mut unlocks = Vec::new();
        for _ in 0..2000 {
            let results = oshi(&mut save, &mut rng, 1);
            let r = results[0];
            if r.item_id == "twin_wan" {
                copies += 1;
                if let Some(hat) = r.signature_unlocked {
                    unlocks.push((copies, r.level_up, hat));
                }
            }
            if copies >= 5 {
                break;
            }
        }
        assert!(copies >= 5, "twin_wan never reached 5 copies");
        assert_eq!(
            unlocks,
            vec![(5, Some(5), "x_hair_clip")],
            "only the fifth copy unlocks the hat"
        );
        assert!(save.is_unlocked("x_hair_clip"));

        // 10-pulls unlock it inside the batch as well.
        let mut save = rich_save(1_000_000);
        save.unlock("twin_wan");
        save.character_levels.insert("twin_wan".into(), 4);
        assert!(!save.is_unlocked("x_hair_clip"));
        let mut rng = Rng::new(11);
        let mut found = None;
        for _ in 0..400 {
            let results = oshi(&mut save, &mut rng, 10);
            if let Some(hat) = results.iter().find_map(|r| r.signature_unlocked) {
                found = Some(hat);
                break;
            }
        }
        assert_eq!(found, Some("x_hair_clip"));
        assert!(save.is_unlocked("x_hair_clip"));
    }

    #[test]
    fn oshis_without_a_signature_item_never_grant_one() {
        let mut save = rich_save(100_000);
        save.unlock("peli_can");
        for _ in 0..10 {
            save.level_up_character("peli_can");
        }
        assert_eq!(
            save.character_copies("peli_can"),
            content::MAX_CHARACTER_LEVEL
        );
        assert_eq!(save.grant_signature_item("peli_can"), None);
    }

    #[test]
    fn banner_pools_split_by_kind() {
        let fresh = SaveData::default();
        let oshi = Banner::Oshi.pool(&fresh);
        assert!(oshi.iter().all(|d| d.kind == content::ItemKind::Character));
        let stage = Banner::Stage.pool(&fresh);
        assert!(stage.iter().all(|d| !matches!(
            d.kind,
            content::ItemKind::Character | content::ItemKind::Bgm
        )));
        let bgm = Banner::Bgm.pool(&fresh);
        assert!(bgm.iter().all(|d| d.kind == content::ItemKind::Bgm));
        // Pools partition the full gacha pool: no item on two banners.
        assert_eq!(
            oshi.len() + stage.len() + bgm.len(),
            content::gacha_pool().len()
        );
        assert!(Banner::Oshi.has_pity());
        assert!(!Banner::Stage.has_pity());
        assert!(!Banner::Bgm.has_pity());
        assert!(oshi.iter().any(|d| d.id == "twin_wan"));
        assert!(stage.iter().any(|d| d.id == "shrine_stairs"));
        assert!(bgm.iter().any(|d| d.id == "hollow_cassette"));
        assert!(
            bgm.iter().all(|d| d.id != "heartbreak_5050"),
            "a starter track"
        );
        // Achievement items stay off every banner.
        for banner in Banner::ALL {
            assert!(banner.pool(&fresh).iter().all(|d| d.id != "server_farm"));
        }
    }

    #[test]
    fn run_payout_is_superchat_money_only() {
        // Height, enemies and time pay nothing: superchats are the only money source.
        assert_eq!(run_payout(&stats(0)), 0);
        assert_eq!(run_payout(&stats(250)), 0);
        let s = RunStats {
            height_m: 250,
            superchat_money: 7,
            run_seconds: 245,
            ..RunStats::default()
        };
        assert_eq!(run_payout(&s), 7);
    }

    #[test]
    fn finish_run_totals_and_best() {
        let mut save = SaveData::default();
        let s = RunStats {
            height_m: 300,
            superchat_money: 12,
            enemies_defeated: 4,
            springs_hit: 6,
            ..RunStats::default()
        };
        let r = finish_run(&mut save, &s);
        assert_eq!(r.money, 12);
        assert!(r.new_best);
        assert_eq!(save.best_height_m, 300);
        assert_eq!(save.total_enemies_defeated, 4);
        assert_eq!(save.total_springs_hit, 6);

        let r2 = finish_run(&mut save, &stats(100));
        assert!(!r2.new_best);
        assert_eq!(save.best_height_m, 300);
    }

    #[test]
    fn achievements_granted_once() {
        let mut save = SaveData::default();
        let s = stats(250);
        let first = finish_run(&mut save, &s);
        assert!(first.achievements.iter().any(|a| a.id == "runs_1"));
        let payout = run_payout(&s);
        assert_eq!(save.money, payout + 50);
        // The same achievement is never granted twice.
        let second = finish_run(&mut save, &s);
        assert!(second.achievements.is_empty());
        assert_eq!(save.money, payout * 2 + 50);
        assert_eq!(save.total_runs, 2);
    }

    #[test]
    fn achievement_item_rewards_unlock() {
        let mut save = SaveData::default();
        let s = RunStats {
            peak_viewers: 10_000,
            ..stats(100)
        };
        let r = finish_run(&mut save, &s);
        let ids: Vec<&str> = r.achievements.iter().map(|a| a.id).collect();
        assert!(ids.contains(&"viewers_2000"));
        assert!(ids.contains(&"viewers_10000"));
        assert!(save.is_unlocked("streamer_bedroom"));
        assert!(save.is_unlocked("pulling_at_3am"));
        assert_eq!(save.best_viewers, 10_000);
        assert_eq!(save.money, run_payout(&s) + 50 + 200 + 400);

        let r = finish_run(&mut save, &stats(5000));
        let ids: Vec<&str> = r.achievements.iter().map(|a| a.id).collect();
        assert!(ids.contains(&"height_5000"));
    }

    #[test]
    fn cumulative_achievements() {
        let mut save = SaveData::default();
        let s = RunStats {
            enemies_defeated: 10,
            slimes_defeated: 10,
            springs_hit: 25,
            shields: 5,
            superstars: 1,
            ..stats(100)
        };
        let r = finish_run(&mut save, &s);
        let ids: Vec<&str> = r.achievements.iter().map(|a| a.id).collect();
        for id in [
            "enemies_1",
            "slimes_10",
            "springs_10",
            "springs_25",
            "shields_5",
            "superstar_1",
        ] {
            assert!(ids.contains(&id), "missing {id}");
        }
        assert!(!ids.contains(&"clouds_10"));
        let s = RunStats {
            clouds_defeated: 10,
            student_halos: 25,
            last_spurts: 24,
            ..stats(100)
        };
        let ids: Vec<&str> = finish_run(&mut save, &s)
            .achievements
            .iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(ids, ["clouds_10", "student_halo_25"]);
        assert_eq!(save.total_last_spurts, 24);
    }

    #[test]
    fn stream_records_and_events_fold_into_the_save() {
        let mut save = SaveData::default();
        let mut s = RunStats {
            superchat_money: 600,
            top_superchat: 20,
            chat_messages: 700,
            run_seconds: 320,
            max_hype_train: 3,
            ..stats(1500)
        };
        s.events_seen[EventKind::MoneyRush.index()] = 1;
        s.events_seen[EventKind::BreakGauntlet.index()] = 1;
        s.events_cleared[EventKind::BreakGauntlet.index()] = 1;
        s.events_seen[EventKind::LoopGauntlet.index()] = 1;
        let ids: Vec<&str> = finish_run(&mut save, &s)
            .achievements
            .iter()
            .map(|a| a.id)
            .collect();
        for id in [
            "hype_train_3",
            "superchat_top_20",
            "event_break_gauntlet",
            "event_money_rush",
        ] {
            assert!(ids.contains(&id), "missing {id}");
        }
        for id in ["superchat_money_1000", "chat_1000", "event_wrap_loop"] {
            assert!(!ids.contains(&id), "{id} unlocked too early");
        }
        assert_eq!(save.events_seen.get("break_gauntlet"), Some(&1));
        assert_eq!(save.events_cleared.get("money_rush"), None);

        let s = RunStats {
            superchat_money: 400,
            chat_messages: 300,
            ..stats(100)
        };
        let ids: Vec<&str> = finish_run(&mut save, &s)
            .achievements
            .iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(ids, ["superchat_money_1000", "chat_1000"]);
        assert_eq!(save.best_run_seconds, 320);
    }

    #[test]
    fn combo_milestones_read_the_best_and_mfc_the_climb_before_a_reuse() {
        let mut save = SaveData::default();
        let s = RunStats {
            max_combo: 600,
            opening_combo: 600,
            height_before_first_reuse: 2499,
            ..stats(3000)
        };
        let ids: Vec<&str> = finish_run(&mut save, &s)
            .achievements
            .iter()
            .map(|a| a.id)
            .collect();
        for id in ["combo_50", "combo_100", "combo_200", "combo_67"] {
            assert!(ids.contains(&id), "missing {id}");
        }
        assert!(!ids.contains(&"combo_full_573"));
        assert_eq!(save.best_height_before_reuse, 2499);
        let s = RunStats {
            height_before_first_reuse: 2500,
            ..stats(4000)
        };
        let got = check_achievements(&mut save, Some(&s));
        assert!(got.iter().any(|a| a.id == "combo_full_573"));
    }

    #[test]
    fn finish_run_folds_the_per_run_bests_into_the_save() {
        let mut save = SaveData::default();
        let s = RunStats {
            opening_combo: 100,
            max_spring_chain: 4,
            height_before_first_kill: 800,
            height_before_first_miss: 900,
            ..stats(1000)
        };
        finish_run(&mut save, &s);
        assert_eq!(save.best_opening_combo, 100);
        assert_eq!(save.best_spring_chain, 4);
        assert_eq!(save.best_height_before_kill, 800);
        assert_eq!(save.best_height_before_miss, 900);

        let s = RunStats {
            opening_combo: 50,
            max_spring_chain: 7,
            height_before_first_kill: 1200,
            height_before_first_miss: 300,
            ..stats(1300)
        };
        finish_run(&mut save, &s);
        assert_eq!(save.best_opening_combo, 100, "bests only go up");
        assert_eq!(save.best_spring_chain, 7);
        assert_eq!(save.best_height_before_kill, 1200);
        assert_eq!(save.best_height_before_miss, 900);
    }

    #[test]
    fn spring_chain_milestones_need_one_run() {
        let mut save = SaveData::default();
        let s = RunStats {
            max_spring_chain: 5,
            ..stats(100)
        };
        let ids: Vec<&str> = finish_run(&mut save, &s)
            .achievements
            .iter()
            .map(|a| a.id)
            .collect();
        assert!(ids.contains(&"spring_chain_3") && ids.contains(&"spring_chain_5"));
        assert!(!ids.contains(&"spring_chain_8"));
    }

    #[test]
    fn pacifist_run_requires_no_kills() {
        let mut save = SaveData::default();
        let mut s = stats(2500);
        assert!(
            check_achievements(&mut save, Some(&s))
                .iter()
                .any(|a| a.id == "pacifist_run")
        );

        let mut save2 = SaveData::default();
        s.enemies_defeated = 1;
        let got = check_achievements(&mut save2, Some(&s));
        assert!(!got.iter().any(|a| a.id == "pacifist_run"));
    }

    #[test]
    fn genocide_run_requires_kills_and_no_escapes() {
        let got = |s: RunStats| {
            check_achievements(&mut SaveData::default(), Some(&s))
                .iter()
                .any(|a| a.id == "genocide_run")
        };
        assert!(!got(stats(2500)), "a run with no kills is not a genocide");
        let clean = RunStats {
            enemies_defeated: 12,
            ..stats(2500)
        };
        assert!(got(clean));
        assert!(!got(RunStats {
            enemies_missed: 1,
            ..clean
        }));
        assert!(!got(stats(2499)));
    }

    #[test]
    fn sensei_level_9_unlocks_blue_envelope_stack() {
        let mut save = SaveData::default();
        save.character_levels.insert("sensei_chan".into(), 8);
        check_achievements(&mut save, None);
        assert!(!save.is_unlocked("blue_envelope_stack"));
        save.character_levels.insert("sensei_chan".into(), 9);
        check_achievements(&mut save, None);
        assert!(save.is_unlocked("blue_envelope_stack"));
    }

    #[test]
    fn boot_check_grants_a_milestone_added_after_its_stat_was_reached() {
        let mut save = SaveData {
            total_springs_hit: 500,
            ..SaveData::default()
        };
        let got = check_achievements(&mut save, None);
        let ids: Vec<&str> = got.iter().map(|a| a.id).collect();
        assert!(ids.contains(&"springs_500"), "{ids:?}");
        assert!(save.is_unlocked("usa_peko"));
        assert!(
            got.iter()
                .all(|a| a.condition.iter().all(|c| !c.stat.is_per_run()))
        );
        assert!(check_achievements(&mut save, None).is_empty());
    }

    #[test]
    fn pull_grants_gacha_milestones() {
        let mut save = rich_save(TEN_PULL_PRICE * 5);
        let mut rng = Rng::new(9);
        pull(&mut save, &mut rng, Banner::Oshi, 1).unwrap();
        assert!(save.unlocked_achievements.iter().any(|id| id == "pulls_1"));
        assert!(
            !save
                .unlocked_achievements
                .iter()
                .any(|id| id == "oshi_ten_pull")
        );
        for _ in 0..5 {
            pull(&mut save, &mut rng, Banner::Oshi, 10).unwrap();
        }
        assert_eq!(save.total_pulls, 51);
        assert_eq!(save.total_oshi_ten_pulls, 5);
        for id in ["oshi_ten_pull", "pulls_50"] {
            assert!(save.unlocked_achievements.iter().any(|u| u == id), "{id}");
        }
        assert!(save.is_unlocked("server_farm"));
    }

    #[test]
    fn merch_ten_pulls_are_not_oshi_ten_pulls() {
        let mut save = rich_save(MERCH_PULL_PRICE * 10);
        pull(&mut save, &mut Rng::new(3), Banner::Stage, 10).unwrap();
        assert_eq!(save.total_oshi_ten_pulls, 0);
    }

    #[test]
    fn achievement_tracks_unlock_with_their_achievement() {
        let mut reg = content::tracks::Registry::default();
        let id = reg.push_test_bundled("midi_achievement_bop", Source::Achievement("runs_1"));
        let mut save = SaveData::default();
        // finish_run consults the global registry, which tests do not install;
        // drive the pure helper with the local registry instead.
        save.unlocked_achievements.push("runs_1".to_owned());
        assert_eq!(grant_achievement_tracks(&mut save, &reg), 1);
        assert!(save.unlocked_bgms.iter().any(|u| u == id));
        assert_eq!(grant_achievement_tracks(&mut save, &reg), 0);

        // Nobody has the achievement yet: nothing is granted.
        let mut other = SaveData::default();
        assert_eq!(grant_achievement_tracks(&mut other, &reg), 0);
        assert!(!other.unlocked_bgms.iter().any(|u| u == id));
    }

    #[test]
    fn whale_grants_the_crown_and_gacha_addict_the_server_farm() {
        let mut save = rich_save(TEN_PULL_PRICE * 10);
        let mut rng = Rng::new(11);
        for _ in 0..10 {
            pull(&mut save, &mut rng, Banner::Oshi, 10).unwrap();
        }
        assert_eq!(save.total_pulls, 100);
        assert!(
            save.unlocked_achievements
                .iter()
                .any(|id| id == "pulls_100")
        );
        assert!(save.is_unlocked("golden_whale_crown"));
        assert!(save.is_unlocked("server_farm"));
        // It is not on any banner's gacha pool.
        assert!(
            !Banner::Stage
                .pool(&save)
                .iter()
                .any(|d| d.id == "server_farm")
        );
    }

    #[test]
    fn viewers_2000_grants_the_bedroom() {
        let mut save = SaveData::default();
        let s = RunStats {
            peak_viewers: 2000,
            ..stats(100)
        };
        let r = finish_run(&mut save, &s);
        assert!(r.achievements.iter().any(|a| a.id == "viewers_2000"));
        assert!(save.is_unlocked("streamer_bedroom"));
    }

    #[test]
    fn load_pass_grants_missing_milestone_items_without_money() {
        // A save that completed both milestones before the backgrounds existed.
        let mut save = SaveData::default();
        save.unlocked_achievements.push("viewers_2000".into());
        save.unlocked_achievements.push("pulls_100".into());
        save.unlocked_achievements.push("pulls_50".into());
        save.unlocked_achievements.push("retired_milestone".into());
        save.money = 42;
        assert_eq!(grant_missing_achievement_items(&mut save), 3);
        assert!(save.is_unlocked("streamer_bedroom"));
        assert!(save.is_unlocked("golden_whale_crown"));
        assert!(save.is_unlocked("server_farm"));
        assert_eq!(save.money, 42, "milestones must not re-pay money");
        // Idempotent.
        assert_eq!(grant_missing_achievement_items(&mut save), 0);
        // Incomplete milestones grant nothing.
        let mut fresh = SaveData::default();
        assert_eq!(grant_missing_achievement_items(&mut fresh), 0);
        assert!(!fresh.is_unlocked("server_farm"));
    }

    #[test]
    fn finishing_every_other_milestone_grants_the_hall_of_legends() {
        let capstone = "all_milestones";
        let others: Vec<String> = content::achievements()
            .iter()
            .map(|a| a.id.to_owned())
            .filter(|id| id != capstone)
            .collect();
        assert_eq!(others[0], "runs_1", "test relies on the first milestone");
        let mut save = SaveData {
            unlocked_achievements: others[1..].to_vec(),
            ..SaveData::default()
        };
        let pct = stat_value(Stat::MilestonesPercent, &save, None).unwrap();
        assert!((90..100).contains(&pct), "{pct}");
        assert!(check_achievements(&mut save, None).is_empty());
        assert!(!save.is_unlocked("hall_of_legends"));

        // The last regular milestone and the capstone land in the same call.
        save.total_runs = 1;
        let got = check_achievements(&mut save, None);
        let ids: Vec<&str> = got.iter().map(|a| a.id).collect();
        assert_eq!(ids, ["runs_1", capstone]);
        assert!(save.is_unlocked("hall_of_legends"));
        assert!(save.is_unlocked("legend_trophy"));
        assert_eq!(stat_value(Stat::MilestonesPercent, &save, None), Some(100));
    }

    #[test]
    fn backgrounds_join_the_stage_banner() {
        let stage = Banner::Stage.pool(&SaveData::default());
        for id in [
            "shrine_stairs",
            "city_pop_rooftop",
            "manga_final_chapter",
            "dome_tour_finale",
        ] {
            assert!(stage.iter().any(|d| d.id == id), "{id}");
        }
        // Achievement items stay off every banner.
        assert!(stage.iter().all(|d| d.id != "streamer_bedroom"));
    }

    #[test]
    fn deterministic_seed_is_reproducible() {
        let mut rng_a = Rng::new(2024);
        let mut rng_b = Rng::new(2024);
        let mut a = rich_save(5000);
        let mut b = rich_save(5000);
        let ra = pull(&mut a, &mut rng_a, Banner::Oshi, 10).unwrap();
        let rb = pull(&mut b, &mut rng_b, Banner::Oshi, 10).unwrap();
        assert_eq!(ra, rb);
        assert_eq!(a, b);
    }
}
