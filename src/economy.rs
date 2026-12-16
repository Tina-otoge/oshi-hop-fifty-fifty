//! Pure gacha/economy logic: per-banner pulls, oshi-banner pity + 50/50, run
//! payouts and achievement rewards. No SFML types; fully unit-tested.
//!
//! Achievement side effects: `pull` and `finish_run` call `check_achievements`
//! themselves and return newly granted achievements in their result types.
//! Callers may also call `check_achievements` directly.

#[cfg(test)]
use crate::content::Source;
use crate::content::{self, AchievementDef, ItemDef, Rarity};
use crate::rng::Rng;
use crate::save::SaveData;

pub const SINGLE_PULL_PRICE: u32 = 50;
pub const TEN_PULL_PRICE: u32 = 450;

pub const S_RATE: f32 = 0.04;
pub const A_RATE: f32 = 0.22;
pub const B_RATE: f32 = 0.74;

pub const SOFT_PITY_START: u32 = 15;
pub const SOFT_PITY_STEP: f32 = 0.08;
pub const HARD_PITY: u32 = 25;
pub const A_PITY: u32 = 10;

/// The three gacha banners. Only the oshi banner has pity and the 50/50;
/// the stage and BGM banners use flat rates.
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

    pub fn title(self) -> &'static str {
        match self {
            Banner::Oshi => "STANDARD OSHI BANNER",
            Banner::Stage => "STAGE & COSMETICS BANNER",
            Banner::Bgm => "BGM BANNER",
        }
    }

    /// Pity counters and the 50/50 target only exist on the oshi banner.
    pub fn has_pity(self) -> bool {
        self == Banner::Oshi
    }

    /// Every item on this banner, any rarity (fallback when a tier is empty).
    pub fn any_pool(self) -> Vec<&'static ItemDef> {
        let mut v = self.pool(Rarity::B);
        v.extend(self.pool(Rarity::A));
        v.extend(self.pool(Rarity::S));
        v
    }

    /// This banner's pool for a rarity tier.
    pub fn pool(self, r: Rarity) -> Vec<&'static ItemDef> {
        content::gacha_pool(r)
            .into_iter()
            .filter(|d| match self {
                Banner::Oshi => d.kind == content::ItemKind::Character,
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
    /// Enemies popped by landing on them; Zero Cycle needs this to stay at 0.
    pub enemies_stomped: u32,
    pub springs_hit: u32,
    /// Whole seconds the run lasted (Clocked In).
    pub run_seconds: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PullResult {
    pub item_id: &'static str,
    pub rarity: Rarity,
    pub is_new: bool,
    /// `Some(new_level)` when this pull was a duplicate character (DESIGN §3.4).
    pub level_up: Option<u32>,
    /// `Some(won)` only when this pull was an S-Rank.
    pub fifty_fifty: Option<bool>,
    /// S-Rank delivered by the post-loss guarantee rather than a won 50/50
    /// (DESIGN §7.4 shows a different line for it).
    pub guaranteed: bool,
}

#[derive(Clone, Debug)]
pub struct RunReward {
    pub money: u32,
    pub new_best: bool,
    pub achievements: Vec<&'static AchievementDef>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopError {
    NotForSale,
    CantAfford,
}

/// S-Rank chance for the upcoming pull, given `pity_s` = consecutive pulls since
/// the last S-Rank. Soft pity starts at `pity_s >= 15` (12%, then +8% each pull);
/// the 25th consecutive pull (pity_s == 24) is a guaranteed S.
pub fn s_chance(pity_s: u32) -> f32 {
    if pity_s + 1 >= HARD_PITY {
        return 1.0;
    }
    if pity_s >= SOFT_PITY_START {
        return (S_RATE + SOFT_PITY_STEP * (pity_s - SOFT_PITY_START + 1) as f32).min(1.0);
    }
    S_RATE
}

/// Expected number of pulls between S-Ranks (absorbing Markov chain).
pub fn expected_pulls_per_s() -> f32 {
    let mut e = [0.0f32; HARD_PITY as usize + 1];
    for p in (0..HARD_PITY as usize).rev() {
        let chance = s_chance(p as u32);
        e[p] = 1.0 + (1.0 - chance) * e[p + 1];
    }
    e[0]
}

/// Grant an item, or handle a duplicate: characters gain a level (DESIGN §3.4),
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

fn roll_rarity(save: &mut SaveData, rng: &mut Rng, banner: Banner) -> Rarity {
    if !banner.has_pity() {
        // Flat rates: no pity counters on the stage/BGM banners.
        let s = S_RATE;
        return if rng.chance(s) {
            Rarity::S
        } else if rng.chance(A_RATE / (1.0 - s).max(f32::EPSILON)) {
            Rarity::A
        } else {
            Rarity::B
        };
    }
    let next_pity_a = save.pity_a + 1;
    let s = s_chance(save.pity_s);
    let rarity = if rng.chance(s) {
        Rarity::S
    } else if next_pity_a >= A_PITY || rng.chance(A_RATE / (1.0 - s).max(f32::EPSILON)) {
        Rarity::A
    } else {
        Rarity::B
    };
    save.pity_a = next_pity_a;
    match rarity {
        Rarity::S => {
            save.pity_s = 0;
            save.pity_a = 0;
        }
        Rarity::A => {
            save.pity_s += 1;
            save.pity_a = 0;
        }
        Rarity::B => save.pity_s += 1,
    }
    rarity
}

/// S-Rank items the 50/50 can target: characters only, so a bundled S-Rank
/// BGM never becomes somebody's 50/50 target (it still drops as an ordinary S).
pub(crate) fn s_targets(pool: &[&'static ItemDef]) -> Vec<&'static ItemDef> {
    let chars: Vec<&'static ItemDef> = pool
        .iter()
        .copied()
        .filter(|d| d.kind == content::ItemKind::Character)
        .collect();
    if chars.is_empty() {
        pool.to_vec()
    } else {
        chars
    }
}

/// Returns (item id, won the 50/50, delivered by the guarantee).
fn pick_s_target(save: &mut SaveData, rng: &mut Rng) -> (&'static str, bool, bool) {
    let pool = s_targets(&content::gacha_pool(Rarity::S));
    if save.guaranteed_target {
        save.guaranteed_target = false;
        let target = save.target_s_character.clone();
        if let Some(def) = pool.iter().find(|d| d.id == target) {
            return (def.id, true, true);
        }
        return (rng.pick(&pool).id, true, true);
    }
    if rng.chance(0.5) {
        let target = save.target_s_character.clone();
        if let Some(def) = pool.iter().find(|d| d.id == target) {
            return (def.id, true, false);
        }
    }
    // Lost the 50/50 (or the target id was invalid): random other S-Rank.
    save.guaranteed_target = true;
    let target = save.target_s_character.clone();
    let others: Vec<&'static ItemDef> = pool.iter().copied().filter(|d| d.id != target).collect();
    if others.is_empty() {
        return (rng.pick(&pool).id, false, false);
    }
    (rng.pick(&others).id, false, false)
}

fn do_pull(save: &mut SaveData, rng: &mut Rng, banner: Banner, result: &mut PullResult) {
    save.total_pulls += 1;
    let rarity = roll_rarity(save, rng, banner);
    let def = if rarity == Rarity::S && banner.has_pity() {
        let (id, won, guaranteed) = pick_s_target(save, rng);
        result.fifty_fifty = Some(won);
        result.guaranteed = guaranteed;
        content::item(id).expect("S pool id resolves")
    } else {
        let pool = banner.pool(rarity);
        if pool.is_empty() {
            // This banner has no items of the rolled rarity: stay on-banner.
            *rng.pick(&banner.any_pool())
        } else {
            *rng.pick(&pool)
        }
    };
    let (is_new, level_up) = grant(save, def);
    result.item_id = def.id;
    result.rarity = rarity;
    result.is_new = is_new;
    result.level_up = level_up;
}

/// Perform `count` pulls (1 or 10) on a banner, charging money up front. The
/// oshi banner applies soft/hard pity, A-pity and the S-Rank 50/50 + guarantee;
/// other banners use flat rates. Calls `check_achievements` (Gacha Addict).
pub fn pull(
    save: &mut SaveData,
    rng: &mut Rng,
    banner: Banner,
    count: u32,
) -> Result<Vec<PullResult>, ShopError> {
    let cost = match count {
        1 => SINGLE_PULL_PRICE,
        10 => TEN_PULL_PRICE,
        _ => return Err(ShopError::NotForSale),
    };
    if !save.spend(cost) {
        return Err(ShopError::CantAfford);
    }
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let mut r = PullResult {
            item_id: "",
            rarity: Rarity::B,
            is_new: false,
            level_up: None,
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
    for a in content::ACHIEVEMENTS {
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
    for a in content::ACHIEVEMENTS {
        if !save.unlocked_achievements.iter().any(|id| id == a.id) {
            continue;
        }
        if let Some(item_id) = a.reward_item
            && save.unlock(item_id)
        {
            granted += 1;
        }
    }
    granted
}

/// Award run money, update cumulative/best stats, then grant achievements.
pub fn finish_run(save: &mut SaveData, stats: &RunStats) -> RunReward {
    let money = run_payout(stats);
    save.earn(money);
    save.total_enemies_defeated += stats.enemies_defeated;
    save.total_springs_hit += stats.springs_hit;
    let new_best = stats.height_m > save.best_height_m;
    if new_best {
        save.best_height_m = stats.height_m;
    }
    let achievements = check_achievements(save, Some(stats));
    RunReward {
        money,
        new_best,
        achievements,
    }
}

fn meets(a: &AchievementDef, save: &SaveData, stats: Option<&RunStats>) -> bool {
    // Cumulative totals are read from the save (finish_run folds the run's
    // stats into them before calling). `stats` is only needed for per-run
    // height and the "no stomps" condition.
    let height = stats.map_or(0, |s| s.height_m).max(save.best_height_m);
    match a.id {
        "debut_stream" => height >= 250,
        "partner_verified" => height >= 1000,
        "front_page_trending" => height >= 2500,
        "whale_ascent_5000" => height >= 5000,
        "first_blood" => save.total_enemies_defeated >= 10,
        "bouncy_castle" => save.total_springs_hit >= 25,
        "zero_cycle" => stats.is_some_and(|s| s.height_m >= 1000 && s.enemies_stomped == 0),
        "gacha_addict" => save.total_pulls >= 30,
        "rate_up_regular" => save.total_pulls >= 100,
        _ => false,
    }
}

/// Grant every newly met achievement once (money + item unlock), returning
/// them in table order. Safe to call at any time; already unlocked ones are
/// skipped.
pub fn check_achievements(
    save: &mut SaveData,
    stats: Option<&RunStats>,
) -> Vec<&'static AchievementDef> {
    let mut granted = Vec::new();
    for a in content::ACHIEVEMENTS {
        if save.unlocked_achievements.iter().any(|id| id == a.id) {
            continue;
        }
        if meets(a, save, stats) {
            save.unlocked_achievements.push(a.id.to_string());
            save.earn(a.reward_money);
            if let Some(item_id) = a.reward_item {
                save.unlock(item_id);
            }
            if let Some(reg) = content::tracks::registry() {
                grant_tracks_for(save, reg, a.id);
            }
            granted.push(a);
        }
    }
    granted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rich_save(money: u32) -> SaveData {
        SaveData {
            money,
            ..SaveData::default()
        }
    }

    fn stats(height: u32) -> RunStats {
        RunStats {
            height_m: height,
            ..RunStats::default()
        }
    }

    #[test]
    fn s_chance_curve() {
        assert_eq!(s_chance(0), 0.04);
        assert_eq!(s_chance(14), 0.04);
        assert!((s_chance(15) - 0.12).abs() < 1e-6);
        assert!((s_chance(16) - 0.20).abs() < 1e-6);
        assert!((s_chance(19) - 0.44).abs() < 1e-6);
        assert_eq!(s_chance(24), 1.0);
        assert_eq!(s_chance(25), 1.0);
    }

    #[test]
    fn expected_rate_is_above_base() {
        let rate = 1.0 / expected_pulls_per_s();
        assert!(rate > 0.04 && rate < 0.09, "expected S rate {rate}");
    }

    #[test]
    fn hard_pity_s_by_pull_25() {
        // Force maximum bad luck: a fresh save at pity 24 must S on next pull.
        let mut save = rich_save(10_000);
        save.pity_s = 24;
        let mut rng = Rng::new(1);
        let out = pull(&mut save, &mut rng, Banner::Oshi, 1).unwrap();
        assert_eq!(out[0].rarity, Rarity::S);
        assert_eq!(save.pity_s, 0);
    }

    #[test]
    fn no_more_than_25_pulls_between_s_ranks() {
        let mut save = rich_save(50 * 1000 * 25);
        let mut rng = Rng::new(12345);
        let mut since = 0u32;
        for _ in 0..1000 {
            let out = pull(&mut save, &mut rng, Banner::Oshi, 1).unwrap();
            since += 1;
            if out[0].rarity == Rarity::S {
                assert!(since <= 25, "S after {since} pulls");
                since = 0;
            }
        }
    }

    #[test]
    fn a_or_better_within_every_10() {
        let mut save = rich_save(50 * 1000 * 10);
        let mut rng = Rng::new(777);
        let mut since = 0u32;
        for _ in 0..2000 {
            let out = pull(&mut save, &mut rng, Banner::Oshi, 1).unwrap();
            since += 1;
            if out[0].rarity != Rarity::B {
                assert!(since <= 10, "A+ after {since} pulls");
                since = 0;
            }
        }
    }

    #[test]
    fn ten_pull_at_most_ten_since_a() {
        let mut save = rich_save(50 * 1000 * 10);
        let mut rng = Rng::new(4242);
        for _ in 0..200 {
            let out = pull(&mut save, &mut rng, Banner::Oshi, 10).unwrap();
            assert_eq!(out.len(), 10);
            let mut since = 0u32;
            for r in &out {
                since += 1;
                if r.rarity != Rarity::B {
                    assert!(since <= 10);
                    since = 0;
                }
            }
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
    fn insufficient_money_error() {
        let mut save = rich_save(49);
        let mut rng = Rng::new(1);
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 1),
            Err(ShopError::CantAfford)
        );
        assert_eq!(save.money, 49);
        assert_eq!(save.total_pulls, 0);
        save.money = 449;
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 10),
            Err(ShopError::CantAfford)
        );
        assert_eq!(save.money, 449);
        assert_eq!(
            pull(&mut save, &mut rng, Banner::Oshi, 3),
            Err(ShopError::NotForSale)
        );
    }

    #[test]
    fn fifty_fifty_guarantee_after_loss() {
        let mut found = false;
        for seed in 0..200u64 {
            let mut save = rich_save(10_000);
            save.pity_s = 24; // force S
            save.target_s_character = "twin_wan".to_string();
            let mut rng = Rng::new(seed);
            let out = pull(&mut save, &mut rng, Banner::Oshi, 1).unwrap();
            assert_eq!(out[0].rarity, Rarity::S);
            match out[0].fifty_fifty {
                Some(false) => {
                    found = true;
                    assert_ne!(out[0].item_id, "twin_wan");
                    assert!(save.guaranteed_target, "loss must set guarantee");
                    // Next S must be the target.
                    save.pity_s = 24;
                    let out2 = pull(&mut save, &mut rng, Banner::Oshi, 1).unwrap();
                    assert_eq!(out2[0].rarity, Rarity::S);
                    assert_eq!(out2[0].item_id, "twin_wan");
                    assert_eq!(out2[0].fifty_fifty, Some(true));
                    assert!(out2[0].guaranteed, "guarantee must be reported");
                    assert!(!save.guaranteed_target);
                    break;
                }
                Some(true) => {
                    assert_eq!(out[0].item_id, "twin_wan");
                    assert!(!out[0].guaranteed, "a won 50/50 is not a guarantee");
                    assert!(!save.guaranteed_target);
                }
                None => panic!("S pull must report 50/50"),
            }
        }
        assert!(found, "expected at least one lost 50/50 across seeds");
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
    fn banner_pools_split_by_kind() {
        for r in [Rarity::B, Rarity::A, Rarity::S] {
            let oshi = Banner::Oshi.pool(r);
            assert!(oshi.iter().all(|d| d.kind == content::ItemKind::Character));
            let stage = Banner::Stage.pool(r);
            assert!(stage.iter().all(|d| !matches!(
                d.kind,
                content::ItemKind::Character | content::ItemKind::Bgm
            )));
            let bgm = Banner::Bgm.pool(r);
            assert!(bgm.iter().all(|d| d.kind == content::ItemKind::Bgm));
            // Pools partition the full gacha pool.
            assert_eq!(
                oshi.len() + stage.len() + bgm.len(),
                content::gacha_pool(r).len()
            );
        }
        assert!(Banner::Oshi.has_pity());
        assert!(!Banner::Stage.has_pity());
        assert!(!Banner::Bgm.has_pity());
        // Known members land on the right banner.
        assert!(
            Banner::Oshi
                .pool(Rarity::S)
                .iter()
                .any(|d| d.id == "twin_wan")
        );
        assert!(
            Banner::Stage
                .pool(Rarity::B)
                .iter()
                .any(|d| d.id == "shrine_stairs")
        );
        assert!(
            Banner::Bgm
                .pool(Rarity::A)
                .iter()
                .any(|d| d.kind == content::ItemKind::Bgm)
        );
    }

    #[test]
    fn non_oshi_banners_use_flat_rates_and_no_pity() {
        let mut save = rich_save(SINGLE_PULL_PRICE * 4000);
        let mut rng = Rng::new(31337);
        for banner in [Banner::Stage, Banner::Bgm] {
            for _ in 0..2000 {
                let out = pull(&mut save, &mut rng, banner, 1).unwrap();
                assert_eq!(out[0].fifty_fifty, None);
                assert!(!out[0].guaranteed);
                let def = content::item(out[0].item_id).unwrap();
                assert!(
                    banner.any_pool().iter().any(|d| d.id == def.id),
                    "{} pulled off-banner {}",
                    def.id,
                    banner.title()
                );
            }
            // Pity counters never moved.
            assert_eq!(save.pity_s, 0);
            assert_eq!(save.pity_a, 0);
            assert!(!save.guaranteed_target);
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
        assert!(first.achievements.iter().any(|a| a.id == "debut_stream"));
        let payout = run_payout(&s);
        assert_eq!(save.money, payout + 100);
        // The same achievement is never granted twice.
        let second = finish_run(&mut save, &s);
        assert!(second.achievements.is_empty());
        assert_eq!(save.money, payout * 2 + 100);
    }

    #[test]
    fn achievement_item_rewards_unlock() {
        let mut save = SaveData::default();
        let s = RunStats {
            height_m: 2500,
            enemies_stomped: 1,
            ..RunStats::default()
        };
        let r = finish_run(&mut save, &s);
        let ids: Vec<&str> = r.achievements.iter().map(|a| a.id).collect();
        assert!(ids.contains(&"front_page_trending"));
        assert!(save.is_unlocked("pulling_at_3am"));
        assert_eq!(save.money, run_payout(&s) + 100 + 200 + 350);

        let s = stats(5000);
        let r = finish_run(&mut save, &s);
        let ids: Vec<&str> = r.achievements.iter().map(|a| a.id).collect();
        assert!(ids.contains(&"whale_ascent_5000"));
        assert!(save.is_unlocked("golden_whale_crown"));
    }

    #[test]
    fn cumulative_achievements() {
        let mut save = SaveData::default();
        let s = RunStats {
            height_m: 100,
            enemies_defeated: 10,
            springs_hit: 25,
            ..RunStats::default()
        };
        let r = finish_run(&mut save, &s);
        let ids: Vec<&str> = r.achievements.iter().map(|a| a.id).collect();
        assert!(ids.contains(&"first_blood"));
        assert!(ids.contains(&"bouncy_castle"));
    }

    #[test]
    fn zero_cycle_requires_no_stomps() {
        let mut save = SaveData::default();
        let mut s = stats(1000);
        assert!(
            check_achievements(&mut save, Some(&s))
                .iter()
                .any(|a| a.id == "zero_cycle")
        );
        assert!(save.is_unlocked("trashcan_lid_hat"));

        let mut save2 = SaveData::default();
        s.enemies_stomped = 1;
        let got = check_achievements(&mut save2, Some(&s));
        assert!(!got.iter().any(|a| a.id == "zero_cycle"));
    }

    #[test]
    fn pull_grants_gacha_addict() {
        let mut save = rich_save(50 * 30);
        let mut rng = Rng::new(9);
        for _ in 0..3 {
            pull(&mut save, &mut rng, Banner::Oshi, 10).unwrap();
        }
        assert_eq!(save.total_pulls, 30);
        assert!(
            save.unlocked_achievements
                .iter()
                .any(|id| id == "gacha_addict")
        );
        assert!(save.is_unlocked("blue_envelope_stack"));
    }

    #[test]
    fn statistical_s_rate_within_bounds() {
        // 100k pulls from a fixed seed; the S rate must sit near the computed
        // long-run expectation (1 / expected_pulls_per_s()).
        let pulls = 100_000u32;
        let mut save = rich_save(SINGLE_PULL_PRICE * pulls);
        let mut rng = Rng::new(0xC0FF_EE12_3456_789A);
        let mut s_count = 0u32;
        let mut a_count = 0u32;
        let mut since_a = 0u32;
        for _ in 0..pulls {
            let out = pull(&mut save, &mut rng, Banner::Oshi, 1).unwrap();
            since_a += 1;
            match out[0].rarity {
                Rarity::S => s_count += 1,
                Rarity::A => a_count += 1,
                Rarity::B => {}
            }
            if out[0].rarity != Rarity::B {
                assert!(since_a <= 10);
                since_a = 0;
            }
        }
        let expected = 1.0 / expected_pulls_per_s();
        let observed = s_count as f32 / pulls as f32;
        assert!(
            (observed - expected).abs() < 0.005,
            "S rate {observed} vs expected {expected}"
        );
        // A rate: base 22%, pushed down by S pulls; loose sanity bounds.
        let a_rate = a_count as f32 / pulls as f32;
        assert!(a_rate > 0.15 && a_rate < 0.25, "A rate {a_rate}");
    }

    #[test]
    fn s_target_is_always_a_character() {
        // Even with a synthetic S-Rank BGM in the pool, the 50/50 picks a character.
        let mut pool: Vec<&'static ItemDef> = content::gacha_pool(Rarity::S);
        let bgm: &'static ItemDef = Box::leak(Box::new(ItemDef {
            id: "synthetic_bgm",
            name: "Synthetic BGM",
            kind: content::ItemKind::Bgm,
            source: Source::Gacha(Rarity::S),
            blurb: "",
        }));
        pool.push(bgm);
        let targets = s_targets(&pool);
        assert!(!targets.is_empty());
        assert!(
            targets
                .iter()
                .all(|d| d.kind == content::ItemKind::Character)
        );
    }

    #[test]
    fn achievement_tracks_unlock_with_their_achievement() {
        let mut reg = content::tracks::Registry::default();
        let id = reg.push_test_bundled("midi_achievement_bop", Source::Achievement("debut_stream"));
        let mut save = SaveData::default();
        // finish_run consults the global registry, which tests do not install;
        // drive the pure helper with the local registry instead.
        save.unlocked_achievements.push("debut_stream".to_owned());
        assert_eq!(grant_achievement_tracks(&mut save, &reg), 1);
        assert!(save.unlocked_bgms.iter().any(|u| u == id));
        assert_eq!(grant_achievement_tracks(&mut save, &reg), 0);

        // Nobody has the achievement yet: nothing is granted.
        let mut other = SaveData::default();
        assert_eq!(grant_achievement_tracks(&mut other, &reg), 0);
        assert!(!other.unlocked_bgms.iter().any(|u| u == id));
    }

    #[test]
    fn rate_up_regular_grants_the_server_farm() {
        let mut save = rich_save(300 * 100);
        let mut rng = Rng::new(11);
        for _ in 0..10 {
            pull(&mut save, &mut rng, Banner::Oshi, 10).unwrap();
        }
        assert_eq!(save.total_pulls, 100);
        assert!(
            save.unlocked_achievements
                .iter()
                .any(|id| id == "rate_up_regular")
        );
        assert!(save.is_unlocked("server_farm"));
        // It is not on any banner's gacha pool.
        assert!(
            !Banner::Stage
                .pool(Rarity::A)
                .iter()
                .any(|d| d.id == "server_farm")
        );
    }

    #[test]
    fn partner_verified_grants_the_bedroom() {
        let mut save = SaveData::default();
        let r = finish_run(&mut save, &stats(1000));
        assert!(r.achievements.iter().any(|a| a.id == "partner_verified"));
        assert!(save.is_unlocked("streamer_bedroom"));
    }

    #[test]
    fn load_pass_grants_missing_milestone_items_without_money() {
        // A save that completed both milestones before the backgrounds existed.
        let mut save = SaveData::default();
        save.unlocked_achievements.push("partner_verified".into());
        save.unlocked_achievements.push("rate_up_regular".into());
        save.unlocked_achievements.push("gacha_addict".into());
        save.money = 42;
        assert_eq!(grant_missing_achievement_items(&mut save), 3);
        assert!(save.is_unlocked("streamer_bedroom"));
        assert!(save.is_unlocked("server_farm"));
        assert!(save.is_unlocked("blue_envelope_stack"));
        assert_eq!(save.money, 42, "milestones must not re-pay money");
        // Idempotent.
        assert_eq!(grant_missing_achievement_items(&mut save), 0);
        // Incomplete milestones grant nothing.
        let mut fresh = SaveData::default();
        assert_eq!(grant_missing_achievement_items(&mut fresh), 0);
        assert!(!fresh.is_unlocked("server_farm"));
    }

    #[test]
    fn backgrounds_join_the_stage_banner() {
        let b = Banner::Stage.pool(Rarity::B);
        assert!(b.iter().any(|d| d.id == "shrine_stairs"));
        assert!(b.iter().any(|d| d.id == "city_pop_rooftop"));
        let a = Banner::Stage.pool(Rarity::A);
        assert!(a.iter().any(|d| d.id == "manga_final_chapter"));
        assert!(a.iter().any(|d| d.id == "dome_tour_finale"));
        // Achievement items stay off every banner.
        assert!(
            Banner::Stage
                .pool(Rarity::A)
                .iter()
                .all(|d| d.id != "streamer_bedroom")
        );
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
