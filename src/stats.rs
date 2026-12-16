//! `--stats`: a markdown table of expected Live Viewers, superchat chances and
//! superchat money ranges across heights and fresh-pad combos (DESIGN §2.2, §7.3.1).
//! Pure formatting over the same constants the simulation rolls with, so the
//! numbers cannot drift from the game.

use crate::game::danmaku::{self, MILESTONES};
use crate::game::expected_viewers;
use crate::ui::fmt_thousands;

/// Heights (m) and combos the table covers.
const HEIGHTS: [u32; 5] = [0, 500, 1000, 2500, 5000];
const COMBOS: [u32; 5] = [0, 25, 50, 75, 100];

fn pct(p: f32) -> String {
    format!("{:.1}%", p * 100.0)
}

/// The milestone burst multiplier at `height_m`, if that height is a milestone.
fn milestone_mult(height_m: u32) -> Option<f32> {
    MILESTONES
        .iter()
        .find(|&&(at, _)| at == height_m)
        .map(|&(_, pool)| pool.superchat_mult())
}

/// The full markdown report: one table row per (combo, height) pair plus the formulas
/// the numbers come from.
pub fn markdown() -> String {
    let mut out = String::new();
    out.push_str("| Combo | Height (m) | Expected viewers | Superchat chance per line | Superchat chance in milestone burst | Money per superchat |\n");
    out.push_str("| ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for &combo in &COMBOS {
        for &h in &HEIGHTS {
            let viewers = expected_viewers(h, combo);
            let line = danmaku::superchat_roll(viewers, 1.0);
            let burst = match milestone_mult(h) {
                Some(mult) => {
                    let p = danmaku::superchat_roll(viewers, mult);
                    if (mult - 1.0).abs() < 1e-6 {
                        pct(p)
                    } else {
                        format!("{} (x{mult:.0})", pct(p))
                    }
                }
                None => "-".to_string(),
            };
            let (lo, hi) = danmaku::superchat_money_range(h);
            out.push_str(&format!(
                "| {combo} | {h} | {} | {} | {burst} | {lo}-{hi} |\n",
                fmt_thousands(viewers),
                pct(line),
            ));
        }
    }
    out.push_str("\nExpected viewers = `max(50, exp(0.268 * sqrt(height) - 2.08)) * (1 + min(combo * 0.005, 1))` (enemy bonus and wobble average out).\n");
    out.push_str("Chance per line = `clamp(0.06 + viewers * 0.00002, 0.06, 0.40)`; big-milestone bursts (1k/2.5k/3k/5k/7.5k) roll x2, new-PB bursts x3, capped at `0.70`.\n");
    out.push_str("Money per superchat = `rand(4..=11) + floor(height / 500)`.\n");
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
        assert!((danmaku::superchat_roll(0, 1.0) - 0.06).abs() < 1e-6);
        assert!((danmaku::superchat_roll(50, 1.0) - 0.061).abs() < 1e-6);
        assert!((danmaku::superchat_roll(100_000, 1.0) - 0.40).abs() < 1e-6);
        assert!((danmaku::superchat_roll(100_000, 2.0) - 0.70).abs() < 1e-6);
    }

    #[test]
    fn milestone_mult_only_on_big_milestones() {
        assert_eq!(milestone_mult(0), None);
        assert_eq!(milestone_mult(500), Some(1.0));
        assert_eq!(milestone_mult(1000), Some(2.0));
        assert_eq!(milestone_mult(2500), Some(2.0));
        assert_eq!(milestone_mult(5000), Some(2.0));
    }

    #[test]
    fn table_has_header_and_one_row_per_pair() {
        let md = markdown();
        assert!(md.starts_with("| Combo | Height (m) |"));
        let rows: Vec<&str> = md.lines().filter(|l| l.starts_with('|')).collect();
        assert_eq!(rows.len(), 2 + HEIGHTS.len() * COMBOS.len());
        assert!(md.contains("| 0 | 0 | 50 | 6.1% | - | 4-11 |"));
        assert!(md.contains("| 100 | 5000 |"));
    }
}
