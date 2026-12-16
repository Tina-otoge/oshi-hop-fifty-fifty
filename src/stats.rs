//! `--stats`: a markdown table of expected Live Viewers, superchat chances and
//! superchat money ranges across heights and fresh-pad combos (DESIGN §2.2, §7.3.1).
//! Pure formatting over the same constants the simulation rolls with, so the
//! numbers cannot drift from the game.

use crate::game::danmaku::{
    self, COMBO_SUPERCHAT_FROM, MILESTONE_GUARANTEED_SUPERCHAT, MILESTONES, SUPERCHAT_COMBO_GAP_S,
};
use crate::game::{HYPE_TRAIN_MAX, expected_viewers, hype_payout};
use crate::ui::fmt_thousands;

/// Heights (m) and combos the table covers.
const HEIGHTS: [u32; 5] = [0, 500, 1000, 2500, 5000];
const COMBOS: [u32; 5] = [0, 25, 50, 75, 100];

fn pct(p: f32) -> String {
    format!("{:.1}%", p * 100.0)
}

/// The milestone burst at `height_m`, if any: its roll multiplier and whether the
/// burst guarantees at least one paying line.
fn milestone_burst(height_m: u32) -> Option<(f32, bool)> {
    MILESTONES
        .iter()
        .find(|&&(at, _)| at == height_m)
        .map(|&(_, pool)| {
            (
                pool.superchat_mult(),
                MILESTONE_GUARANTEED_SUPERCHAT.contains(&pool),
            )
        })
}

/// The full markdown report: one table row per (combo, height) pair plus the formulas
/// and guarantees the numbers come from.
pub fn markdown() -> String {
    let mut out = String::new();
    out.push_str("| Combo | Height (m) | Expected viewers | Superchat chance per line | Superchat chance in milestone burst | Forced superchat | Money per superchat | At HYPE x9 |\n");
    out.push_str("| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for &combo in &COMBOS {
        let forced = if combo > COMBO_SUPERCHAT_FROM {
            format!("every {SUPERCHAT_COMBO_GAP_S:.0} s")
        } else {
            "-".to_string()
        };
        for &h in &HEIGHTS {
            let viewers = expected_viewers(h, combo);
            let line = danmaku::superchat_roll(viewers, combo, 1.0);
            let burst = match milestone_burst(h) {
                Some((mult, guaranteed)) => {
                    let p = danmaku::superchat_roll(viewers, combo, mult);
                    let mut cell = pct(p);
                    if (mult - 1.0).abs() >= 1e-6 {
                        cell = format!("{cell} (x{mult:.0})");
                    }
                    if guaranteed {
                        cell = format!("{cell}, min 1");
                    }
                    cell
                }
                None => "-".to_string(),
            };
            let (lo, hi) = danmaku::superchat_money_range(h);
            // The hype-train multiplier applies after the chat roll (owned by the game).
            let paid = format!("{}", hype_payout(lo, HYPE_TRAIN_MAX))
                + &format!("-{}", hype_payout(hi, HYPE_TRAIN_MAX));
            out.push_str(&format!(
                "| {combo} | {h} | {} | {} | {burst} | {forced} | {lo}-{hi} | {paid} |\n",
                fmt_thousands(viewers),
                pct(line),
            ));
        }
    }
    out.push_str("\nExpected viewers = `max(50, exp(0.268 * sqrt(height) - 2.08)) * (1 + min(combo * 0.005, 1))` (enemy bonus and wobble average out).\n");
    out.push_str("Chance per line = `clamp(0.06 + viewers * 0.00002, 0.06, 0.40) + combo * 0.004`; big-milestone bursts (1k/2.5k/3k/5k/7.5k) roll x2, new-PB bursts x3, capped at `0.70`.\n");
    out.push_str("The 500 m and 1,000 m milestone bursts guarantee at least one paying line (`min 1`), whatever the combo.\n");
    out.push_str("Combo above 40 forces a superchat at least every 3 s while climbing.\n");
    out.push_str("Money per superchat = `rand(4..=11) + floor(height / 500)`.\n");
    out.push_str("At HYPE x9 = the same amount after the hype-train multiplier `1 + 0.03 * (level - 1)`, applied by the game after the chat roll (`1` below level 2, `x1.24` at 9).\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::combo_hype;

    #[test]
    fn money_range_follows_height() {
        assert_eq!(danmaku::superchat_money_range(0), (4, 11));
        assert_eq!(danmaku::superchat_money_range(499), (4, 11));
        assert_eq!(danmaku::superchat_money_range(500), (5, 12));
        assert_eq!(danmaku::superchat_money_range(1000), (6, 13));
        assert_eq!(danmaku::superchat_money_range(2500), (9, 16));
        assert_eq!(danmaku::superchat_money_range(5000), (14, 21));
    }

    #[test]
    fn viewers_grow_with_height_and_combo() {
        assert_eq!(expected_viewers(0, 0), 50);
        assert!(expected_viewers(500, 0) >= 50);
        assert!(expected_viewers(1000, 0) > expected_viewers(500, 0));
        assert!(expected_viewers(5000, 0) > expected_viewers(1000, 0));
        assert!(expected_viewers(500, 100) > expected_viewers(500, 0));
        assert_eq!(combo_hype(0), 0.0);
        assert_eq!(combo_hype(100), 0.5);
        assert_eq!(combo_hype(1000), 1.0, "hype caps at x2 viewers");
    }

    #[test]
    fn roll_floors_and_caps() {
        assert!((danmaku::superchat_roll(0, 0, 1.0) - 0.06).abs() < 1e-6);
        assert!((danmaku::superchat_roll(50, 0, 1.0) - 0.061).abs() < 1e-6);
        assert!((danmaku::superchat_roll(100_000, 0, 1.0) - 0.40).abs() < 1e-6);
        assert!((danmaku::superchat_roll(100_000, 0, 2.0) - 0.70).abs() < 1e-6);
    }

    #[test]
    fn combo_raises_the_roll() {
        let at_0m = |combo: u32| danmaku::superchat_roll(50, combo, 1.0);
        assert!(at_0m(0) < at_0m(25) && at_0m(25) < at_0m(50));
        assert!(at_0m(50) < at_0m(75) && at_0m(75) < at_0m(100));
        assert!((danmaku::superchat_roll(50, 100, 1.0) - 0.461).abs() < 1e-3);
        // The combo term can push past the viewer cap up to the roll cap.
        assert!((danmaku::superchat_roll(100_000, 100, 1.0) - 0.70).abs() < 1e-6);
    }

    #[test]
    fn milestone_burst_mult_and_guarantee() {
        assert_eq!(milestone_burst(0), None);
        assert_eq!(milestone_burst(500), Some((1.0, true)));
        assert_eq!(milestone_burst(1000), Some((2.0, true)));
        assert_eq!(milestone_burst(2500), Some((2.0, false)));
        assert_eq!(milestone_burst(5000), Some((2.0, false)));
    }

    #[test]
    fn table_has_header_and_one_row_per_pair() {
        let md = markdown();
        assert!(md.starts_with("| Combo | Height (m) |"));
        let rows: Vec<&str> = md.lines().filter(|l| l.starts_with('|')).collect();
        assert_eq!(rows.len(), 2 + HEIGHTS.len() * COMBOS.len());
        // combo 0 at 0 m: 50 viewers, base roll, no milestone, no forced gap.
        assert!(md.contains("| 0 | 0 | 50 | 6.1% | - | - | 4-11 | 5-14 |"));
        // combo 100 at 5,000 m: forced every 3 s, milestone burst capped at 70%.
        assert!(md.contains("| 100 | 5000 |"));
        assert!(md.contains("70.0% (x2)"));
        assert!(md.contains("every 3 s"));
        // the 500 m and 1,000 m bursts carry the guarantee mark.
        assert!(md.contains("6.1%, min 1"));
        assert!(md.contains("(x2), min 1"));
        assert!(md.contains("At HYPE x9"));
        assert!(md.contains("x1.24"));
    }
}
