//! Pure gacha/economy logic: pulls, pity, 50/50, spark shop, run payouts and
//! achievement rewards. No SFML types; fully unit-tested.
//!
//! Achievement side effects: `pull` and `finish_run` call `check_achievements`
//! themselves and return newly granted achievements in their result types.
//! `buy` does not (shop purchases cannot complete a milestone). Callers may
//! also call `check_achievements` directly.

use crate::content::{self, AchievementDef, ItemDef, Perk, Rarity, Source};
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

pub const SPARKS_B: u32 = 10;
pub const SPARKS_B_ALL_OWNED: u32 = 15;
pub const SPARKS_A: u32 = 25;
pub const SPARKS_S: u32 = 60;

pub const SHOP_B_SPARKS: u32 = 30;
pub const SHOP_B_MONEY: u32 = 120;
pub const SHOP_A_SPARKS: u32 = 75;
pub const SHOP_A_MONEY: u32 = 320;
pub const SHOP_S_SPARKS: u32 = 150;

pub const COMFY_VIBES_BONUS: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RunStats {
    pub height_m: u32,
    /// Money paid by superchats during the run (DESIGN §7.3.1).
    pub superchat_money: u32,
    pub enemy_money: u32,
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
    pub sparks_gained: u32,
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
pub enum Currency {
    Money,
    Sparks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShopError {
    AlreadyOwned,
    NotForSale,
    CantAfford,
    WrongCurrency,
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

fn price_of(rarity: Rarity, currency: Currency) -> Option<u32> {
    match (rarity, currency) {
        (Rarity::B, Currency::Sparks) => Some(SHOP_B_SPARKS),
        (Rarity::B, Currency::Money) => Some(SHOP_B_MONEY),
        (Rarity::A, Currency::Sparks) => Some(SHOP_A_SPARKS),
        (Rarity::A, Currency::Money) => Some(SHOP_A_MONEY),
        (Rarity::S, Currency::Sparks) => Some(SHOP_S_SPARKS),
        (Rarity::S, Currency::Money) => None,
    }
}

/// Shop price for an item in the given currency, if it is for sale at all.
pub fn price(item_id: &str, currency: Currency) -> Option<u32> {
    let def = content::item(item_id)?;
    match def.source {
        Source::Gacha(rarity) => price_of(rarity, currency),
        Source::Default | Source::Achievement(_) => None,
    }
}

/// All gacha items, used for "all B owned" spark checks.
fn all_owned_of(save: &SaveData, rarity: Rarity) -> bool {
    content::gacha_pool(rarity)
        .iter()
        .all(|def| save.is_unlocked(def.id))
}

fn dupe_sparks(save: &SaveData, rarity: Rarity) -> u32 {
    match rarity {
        Rarity::B => {
            if all_owned_of(save, Rarity::B) {
                SPARKS_B_ALL_OWNED
            } else {
                SPARKS_B
            }
        }
        Rarity::A => SPARKS_A,
        Rarity::S => SPARKS_S,
    }
}

/// Grant an item or convert it into sparks. Returns (is_new, sparks_gained).
fn grant(save: &mut SaveData, def: &ItemDef) -> (bool, u32) {
    if save.unlock(def.id) {
        (true, 0)
    } else {
        let rarity = match def.source {
            Source::Gacha(r) => r,
            _ => Rarity::B,
        };
        let sparks = dupe_sparks(save, rarity);
        save.sparks += sparks;
        (false, sparks)
    }
}

fn roll_rarity(save: &mut SaveData, rng: &mut Rng) -> Rarity {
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

fn do_pull(save: &mut SaveData, rng: &mut Rng, result: &mut PullResult) {
    save.total_pulls += 1;
    let rarity = roll_rarity(save, rng);
    let def = if rarity == Rarity::S {
        let (id, won, guaranteed) = pick_s_target(save, rng);
        result.fifty_fifty = Some(won);
        result.guaranteed = guaranteed;
        content::item(id).expect("S pool id resolves")
    } else {
        *rng.pick(&content::gacha_pool(rarity))
    };
    let (is_new, sparks) = grant(save, def);
    result.item_id = def.id;
    result.rarity = rarity;
    result.is_new = is_new;
    result.sparks_gained = sparks;
}

/// Perform `count` pulls (1 or 10), charging money up front. Applies pity,
/// hard/soft pity, A-pity, the S-Rank 50/50 + guarantee, and dupe sparks.
/// Calls `check_achievements` (Gacha Addict) before returning.
pub fn pull(save: &mut SaveData, rng: &mut Rng, count: u32) -> Result<Vec<PullResult>, ShopError> {
    let cost = match count {
        1 => SINGLE_PULL_PRICE,
        10 => TEN_PULL_PRICE,
        _ => return Err(ShopError::NotForSale),
    };
    if save.money < cost {
        return Err(ShopError::CantAfford);
    }
    save.money -= cost;
    let mut out = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let mut r = PullResult {
            item_id: "",
            rarity: Rarity::B,
            is_new: false,
            sparks_gained: 0,
            fifty_fifty: None,
            guaranteed: false,
        };
        do_pull(save, rng, &mut r);
        out.push(r);
    }
    check_achievements(save, None);
    Ok(out)
}

/// Run payout: height (`floor(h/12)`, min 5 if h >= 20) + superchat and
/// enemy money. Comfy Vibes adds +5% to the height component (rounded up).
pub fn run_payout(stats: &RunStats, perk: Perk) -> u32 {
    let mut height = if stats.height_m >= 20 {
        (stats.height_m / 12).max(5)
    } else {
        stats.height_m / 12
    };
    if perk == Perk::ComfyVibes {
        height = (height as f32 * (1.0 + COMFY_VIBES_BONUS)).ceil() as u32;
    }
    let mut bonus = 0;
    if perk == Perk::ClockedIn {
        bonus = stats.run_seconds.saturating_sub(120) / 10;
    }
    height + stats.superchat_money + stats.enemy_money + bonus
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
pub fn finish_run(save: &mut SaveData, stats: &RunStats, perk: Perk) -> RunReward {
    let money = run_payout(stats, perk);
    save.money += money;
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
            save.money += a.reward_money;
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

/// Buy an item directly from the spark exchange shop.
pub fn buy(save: &mut SaveData, item_id: &str, currency: Currency) -> Result<(), ShopError> {
    let Some(def) = content::item(item_id) else {
        return Err(ShopError::NotForSale);
    };
    if matches!(def.source, Source::Default | Source::Achievement(_)) {
        return Err(ShopError::NotForSale);
    }
    let Some(cost) = price(item_id, currency) else {
        return Err(ShopError::WrongCurrency);
    };
    if save.is_unlocked(item_id) {
        return Err(ShopError::AlreadyOwned);
    }
    let balance = match currency {
        Currency::Money => save.money,
        Currency::Sparks => save.sparks,
    };
    if balance < cost {
        return Err(ShopError::CantAfford);
    }
    match currency {
        Currency::Money => save.money -= cost,
        Currency::Sparks => save.sparks -= cost,
    }
    save.unlock(item_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rich_save(money: u32, sparks: u32) -> SaveData {
        SaveData {
            money,
            sparks,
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
        let mut save = rich_save(10_000, 0);
        save.pity_s = 24;
        let mut rng = Rng::new(1);
        let out = pull(&mut save, &mut rng, 1).unwrap();
        assert_eq!(out[0].rarity, Rarity::S);
        assert_eq!(save.pity_s, 0);
    }

    #[test]
    fn no_more_than_25_pulls_between_s_ranks() {
        let mut save = rich_save(50 * 1000 * 25, 0);
        let mut rng = Rng::new(12345);
        let mut since = 0u32;
        for _ in 0..1000 {
            let out = pull(&mut save, &mut rng, 1).unwrap();
            since += 1;
            if out[0].rarity == Rarity::S {
                assert!(since <= 25, "S after {since} pulls");
                since = 0;
            }
        }
    }

    #[test]
    fn a_or_better_within_every_10() {
        let mut save = rich_save(50 * 1000 * 10, 0);
        let mut rng = Rng::new(777);
        let mut since = 0u32;
        for _ in 0..2000 {
            let out = pull(&mut save, &mut rng, 1).unwrap();
            since += 1;
            if out[0].rarity != Rarity::B {
                assert!(since <= 10, "A+ after {since} pulls");
                since = 0;
            }
        }
    }

    #[test]
    fn ten_pull_at_most_ten_since_a() {
        let mut save = rich_save(50 * 1000 * 10, 0);
        let mut rng = Rng::new(4242);
        for _ in 0..200 {
            let out = pull(&mut save, &mut rng, 10).unwrap();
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
    fn insufficient_money_error() {
        let mut save = rich_save(49, 0);
        let mut rng = Rng::new(1);
        assert_eq!(pull(&mut save, &mut rng, 1), Err(ShopError::CantAfford));
        assert_eq!(save.money, 49);
        assert_eq!(save.total_pulls, 0);
        save.money = 449;
        assert_eq!(pull(&mut save, &mut rng, 10), Err(ShopError::CantAfford));
        assert_eq!(save.money, 449);
        assert_eq!(pull(&mut save, &mut rng, 3), Err(ShopError::NotForSale));
    }

    #[test]
    fn fifty_fifty_guarantee_after_loss() {
        let mut found = false;
        for seed in 0..200u64 {
            let mut save = rich_save(10_000, 0);
            save.pity_s = 24; // force S
            save.target_s_character = "twin_wan".to_string();
            let mut rng = Rng::new(seed);
            let out = pull(&mut save, &mut rng, 1).unwrap();
            assert_eq!(out[0].rarity, Rarity::S);
            match out[0].fifty_fifty {
                Some(false) => {
                    found = true;
                    assert_ne!(out[0].item_id, "twin_wan");
                    assert!(save.guaranteed_target, "loss must set guarantee");
                    // Next S must be the target.
                    save.pity_s = 24;
                    let out2 = pull(&mut save, &mut rng, 1).unwrap();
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
    fn b_dupe_sparks() {
        let mut save = SaveData::default();
        let def = content::item("cardboard_crown").unwrap();
        assert_eq!(grant(&mut save, def), (true, 0));
        // Not all B items owned yet -> +10.
        assert_eq!(grant(&mut save, def), (false, 10));
        assert_eq!(save.sparks, 10);
        for b in content::gacha_pool(Rarity::B) {
            save.unlock(b.id);
        }
        // All B items owned -> +15.
        assert_eq!(grant(&mut save, def), (false, 15));
        assert_eq!(save.sparks, 25);
    }

    #[test]
    fn a_and_s_dupe_sparks() {
        let mut save = SaveData::default();
        let a = content::item("racco").unwrap();
        let s = content::item("twin_wan").unwrap();
        grant(&mut save, a);
        assert_eq!(grant(&mut save, a), (false, 25));
        grant(&mut save, s);
        assert_eq!(grant(&mut save, s), (false, 60));
        assert_eq!(save.sparks, 85);
    }

    #[test]
    fn shop_prices() {
        assert_eq!(price("cardboard_crown", Currency::Sparks), Some(30));
        assert_eq!(price("cardboard_crown", Currency::Money), Some(120));
        assert_eq!(price("racco", Currency::Sparks), Some(75));
        assert_eq!(price("racco", Currency::Money), Some(320));
        assert_eq!(price("twin_wan", Currency::Sparks), Some(150));
        assert_eq!(price("twin_wan", Currency::Money), None);
        assert_eq!(price("sketchbook_mint", Currency::Sparks), None);
        assert_eq!(price("trashcan_lid_hat", Currency::Sparks), None);
        assert_eq!(price("nope", Currency::Sparks), None);
    }

    #[test]
    fn buy_flows_and_errors() {
        let mut save = rich_save(0, 30);
        // Sparks purchase of a B item.
        assert_eq!(buy(&mut save, "cardboard_crown", Currency::Sparks), Ok(()));
        assert!(save.is_unlocked("cardboard_crown"));
        assert_eq!(save.sparks, 0);
        // Already owned.
        assert_eq!(
            buy(&mut save, "cardboard_crown", Currency::Sparks),
            Err(ShopError::AlreadyOwned)
        );

        // Money purchase of an A item.
        save.money = 320;
        assert_eq!(buy(&mut save, "racco", Currency::Money), Ok(()));
        assert_eq!(save.money, 0);
        assert!(save.is_unlocked("racco"));

        // Cannot afford.
        assert_eq!(
            buy(&mut save, "pebbo", Currency::Sparks),
            Err(ShopError::CantAfford)
        );
        save.sparks = 10;
        assert_eq!(
            buy(&mut save, "pebbo", Currency::Sparks),
            Err(ShopError::CantAfford)
        );

        // S-Rank is sparks-only.
        save.sparks = 1000;
        assert_eq!(
            buy(&mut save, "twin_wan", Currency::Money),
            Err(ShopError::WrongCurrency)
        );
        assert_eq!(buy(&mut save, "twin_wan", Currency::Sparks), Ok(()));
        assert_eq!(save.sparks, 850);

        // Defaults and achievement items are not for sale.
        assert_eq!(
            buy(&mut save, "mochi_tan", Currency::Money),
            Err(ShopError::NotForSale)
        );
        assert_eq!(
            buy(&mut save, "golden_whale_crown", Currency::Money),
            Err(ShopError::NotForSale)
        );
        assert_eq!(
            buy(&mut save, "nope", Currency::Money),
            Err(ShopError::NotForSale)
        );
    }

    #[test]
    fn run_payout_examples() {
        assert_eq!(run_payout(&stats(0), Perk::ComfyVibes), 0);
        assert_eq!(run_payout(&stats(19), Perk::TrashcanDiver), 1);
        // Min 5 once height >= 20.
        assert_eq!(run_payout(&stats(20), Perk::TrashcanDiver), 5);
        assert_eq!(run_payout(&stats(60), Perk::TrashcanDiver), 5);
        assert_eq!(run_payout(&stats(120), Perk::TrashcanDiver), 10);
        assert_eq!(run_payout(&stats(250), Perk::TrashcanDiver), 20);
        // Comfy Vibes: +5% on the height component, rounded up.
        assert_eq!(run_payout(&stats(120), Perk::ComfyVibes), 11);
        assert_eq!(run_payout(&stats(250), Perk::ComfyVibes), 21);
        // Superchat and enemy money are added verbatim.
        let s = RunStats {
            height_m: 120,
            superchat_money: 7,
            enemy_money: 9,
            ..RunStats::default()
        };
        assert_eq!(run_payout(&s, Perk::PebbleTax), 10 + 7 + 9);
    }

    #[test]
    fn clocked_in_pays_overtime_only_past_two_minutes() {
        let timed = |secs| RunStats {
            height_m: 120,
            run_seconds: secs,
            ..RunStats::default()
        };
        assert_eq!(run_payout(&timed(0), Perk::ClockedIn), 10);
        assert_eq!(run_payout(&timed(119), Perk::ClockedIn), 10);
        assert_eq!(run_payout(&timed(120), Perk::ClockedIn), 10);
        assert_eq!(run_payout(&timed(129), Perk::ClockedIn), 10);
        assert_eq!(run_payout(&timed(130), Perk::ClockedIn), 11);
        assert_eq!(run_payout(&timed(245), Perk::ClockedIn), 22);
        // Overtime is hers alone.
        assert_eq!(run_payout(&timed(245), Perk::ComfyVibes), 11);
    }

    #[test]
    fn finish_run_totals_and_best() {
        let mut save = SaveData::default();
        let s = RunStats {
            height_m: 300,
            enemies_defeated: 4,
            springs_hit: 6,
            ..RunStats::default()
        };
        let r = finish_run(&mut save, &s, Perk::ComfyVibes);
        assert_eq!(r.money, 27); // 300/12 = 25, +5% -> 26.25 ceil 27
        assert!(r.new_best);
        assert_eq!(save.best_height_m, 300);
        assert_eq!(save.total_enemies_defeated, 4);
        assert_eq!(save.total_springs_hit, 6);

        let r2 = finish_run(&mut save, &stats(100), Perk::ComfyVibes);
        assert!(!r2.new_best);
        assert_eq!(save.best_height_m, 300);
    }

    #[test]
    fn achievements_granted_once() {
        let mut save = SaveData::default();
        let s = stats(250);
        let first = finish_run(&mut save, &s, Perk::ComfyVibes);
        assert!(first.achievements.iter().any(|a| a.id == "debut_stream"));
        let payout = run_payout(&s, Perk::ComfyVibes);
        assert_eq!(save.money, payout + 100);
        // The same achievement is never granted twice.
        let second = finish_run(&mut save, &s, Perk::ComfyVibes);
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
        let r = finish_run(&mut save, &s, Perk::ComfyVibes);
        let ids: Vec<&str> = r.achievements.iter().map(|a| a.id).collect();
        assert!(ids.contains(&"front_page_trending"));
        assert!(save.is_unlocked("pulling_at_3am"));
        assert_eq!(
            save.money,
            run_payout(&s, Perk::ComfyVibes) + 100 + 200 + 350
        );

        let s = stats(5000);
        let r = finish_run(&mut save, &s, Perk::ComfyVibes);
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
        let r = finish_run(&mut save, &s, Perk::ComfyVibes);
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
        let mut save = rich_save(50 * 30, 0);
        let mut rng = Rng::new(9);
        for _ in 0..3 {
            pull(&mut save, &mut rng, 10).unwrap();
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
        let mut save = rich_save(SINGLE_PULL_PRICE * pulls, 0);
        let mut rng = Rng::new(0xC0FF_EE12_3456_789A);
        let mut s_count = 0u32;
        let mut a_count = 0u32;
        let mut since_a = 0u32;
        for _ in 0..pulls {
            let out = pull(&mut save, &mut rng, 1).unwrap();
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
        let mut save = rich_save(300 * 100, 0);
        let mut rng = Rng::new(11);
        for _ in 0..10 {
            pull(&mut save, &mut rng, 10).unwrap();
        }
        assert_eq!(save.total_pulls, 100);
        assert!(
            save.unlocked_achievements
                .iter()
                .any(|id| id == "rate_up_regular")
        );
        assert!(save.is_unlocked("server_farm"));
        // It is not sold in the shop and not in the gacha pools.
        assert_eq!(price("server_farm", Currency::Sparks), None);
        assert!(
            !content::gacha_pool(Rarity::A)
                .iter()
                .any(|d| d.id == "server_farm")
        );
    }

    #[test]
    fn partner_verified_grants_the_bedroom() {
        let mut save = SaveData::default();
        let r = finish_run(&mut save, &stats(1000), Perk::ComfyVibes);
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
    fn backgrounds_join_the_gacha_pools() {
        let b = content::gacha_pool(Rarity::B);
        assert!(b.iter().any(|d| d.id == "shrine_stairs"));
        assert!(b.iter().any(|d| d.id == "city_pop_rooftop"));
        let a = content::gacha_pool(Rarity::A);
        assert!(a.iter().any(|d| d.id == "manga_final_chapter"));
        assert!(a.iter().any(|d| d.id == "dome_tour_finale"));
        // Shop prices follow the tier.
        assert_eq!(price("shrine_stairs", Currency::Sparks), Some(30));
        assert_eq!(price("shrine_stairs", Currency::Money), Some(120));
        assert_eq!(price("dome_tour_finale", Currency::Sparks), Some(75));
        assert_eq!(price("dome_tour_finale", Currency::Money), Some(320));
        assert_eq!(price("streamer_bedroom", Currency::Sparks), None);
    }

    #[test]
    fn deterministic_seed_is_reproducible() {
        let mut rng_a = Rng::new(2024);
        let mut rng_b = Rng::new(2024);
        let mut a = rich_save(5000, 0);
        let mut b = rich_save(5000, 0);
        let ra = pull(&mut a, &mut rng_a, 10).unwrap();
        let rb = pull(&mut b, &mut rng_b, 10).unwrap();
        assert_eq!(ra, rb);
        assert_eq!(a, b);
    }
}
