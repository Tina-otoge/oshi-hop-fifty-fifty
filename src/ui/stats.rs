//! Stats: read-only drag-scrollable cards of lifetime records and totals from the save.

use macroquad::math::Rect;

use super::widgets;
use super::{Ctx, Dest, Nav, Scroll, character_collection, fmt_thousands, owned_of_kind};
use crate::clock;
use crate::content;
use crate::game::events::EVENT_KINDS;
use crate::render::{self, Align, COIN, palette as pal, v2};
use crate::save::SaveData;

const VIEW: Rect = Rect {
    x: 0.0,
    y: 72.0,
    w: 480.0,
    h: 700.0 + render::EXTRA_H,
};
const CARD_X: f32 = 18.0;
const CARD_W: f32 = 444.0;
const TITLE_H: f32 = 38.0;
const ROW_H: f32 = 26.0;
const CARD_PAD: f32 = 8.0;
const GAP: f32 = 12.0;

const COSMETIC_KINDS: [content::ItemKind; 4] = [
    content::ItemKind::Hat,
    content::ItemKind::Trail,
    content::ItemKind::PlatformSkin,
    content::ItemKind::Background,
];

struct Section {
    title: &'static str,
    rows: Vec<(&'static str, String)>,
}

impl Section {
    fn height(&self) -> f32 {
        TITLE_H + self.rows.len() as f32 * ROW_H + CARD_PAD
    }
}

fn meters(m: u32) -> String {
    format!("{}m", fmt_thousands(m))
}

fn money(n: u32) -> String {
    format!("{COIN}{}", fmt_thousands(n))
}

fn duration(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Playtime as `2h 05m`, `7m 12s` or `40s`.
fn playtime(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3_600, (seconds % 3_600) / 60, seconds % 60);
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}

/// `unix` in the device's timezone, or `Unknown` for 0 (saves from before launches
/// were recorded).
fn datetime(unix: u64) -> String {
    if unix == 0 {
        return "Unknown".to_string();
    }
    format_datetime(unix, clock::local_offset_secs(unix))
}

/// `2026-12-17 14:03` at `offset_secs` east of UTC, or `2026-12-17 14:03 UTC` when
/// the device's timezone is unknown.
fn format_datetime(unix: u64, offset_secs: Option<i32>) -> String {
    let (y, mo, d, hh, mi, _) =
        clock::civil_from_unix(clock::shift(unix, offset_secs.unwrap_or(0)));
    let zone = if offset_secs.is_some() { "" } else { " UTC" };
    format!("{y:04}-{mo:02}-{d:02} {hh:02}:{mi:02}{zone}")
}

fn of(cur: u32, total: u32) -> String {
    format!("{} / {}", fmt_thousands(cur), fmt_thousands(total))
}

/// `previous_launch` is the session before this one (0 = this is the first recorded).
fn sections(s: &SaveData, previous_launch: u64) -> Vec<Section> {
    let n = fmt_thousands;
    let ((owned_chars, total_chars), (lv_max, _)) = character_collection(s);
    let (owned_cosmetics, total_cosmetics) = COSMETIC_KINDS.iter().fold((0, 0), |(o, t), kind| {
        let (oo, tt) = owned_of_kind(s, *kind);
        (o + oo, t + tt)
    });
    let bgms = content::tracks::all_bgms();
    let owned_bgms = bgms.iter().filter(|b| s.is_unlocked(b.id)).count() as u32;
    let count =
        |map: &std::collections::BTreeMap<String, u32>, id: &str| map.get(id).copied().unwrap_or(0);
    let last_launch = if previous_launch == 0 {
        "This one".to_string()
    } else {
        datetime(previous_launch)
    };
    vec![
        Section {
            title: "PLAYTIME",
            rows: vec![
                ("First launch", datetime(s.first_launch_unix)),
                ("Last launch", last_launch),
                ("Time in game", playtime(s.seconds_in_game)),
                ("Time in menus", playtime(s.seconds_in_menu)),
                (
                    "Total time",
                    playtime(s.seconds_in_game + s.seconds_in_menu),
                ),
            ],
        },
        Section {
            title: "RECORDS",
            rows: vec![
                ("Highest climb", meters(s.best_height_m)),
                ("Longest stream", duration(s.best_run_seconds)),
                ("Peak viewers", n(s.best_viewers)),
                ("Best combo", n(s.best_combo)),
                ("Best opening combo", n(s.best_opening_combo)),
                ("Biggest hype train", n(s.best_hype_train)),
                ("Bunny springs in a row", n(s.best_spring_chain)),
                ("Biggest superchat", money(s.best_superchat)),
                ("Climb before a kill", meters(s.best_height_before_kill)),
                ("Climb before a reuse", meters(s.best_height_before_reuse)),
                ("Climb before an escape", meters(s.best_height_before_miss)),
            ],
        },
        Section {
            title: "TOTALS",
            rows: vec![
                ("Streams", n(s.total_runs)),
                ("Enemies defeated", n(s.total_enemies_defeated)),
                ("Slimes defeated", n(s.total_slimes_defeated)),
                ("Clouds defeated", n(s.total_clouds_defeated)),
                ("Bunny springs bounced", n(s.total_springs_hit)),
                ("Shields picked up", n(s.total_shields)),
                ("Superstars", n(s.total_superstars)),
                ("Student Halos", n(s.total_student_halos)),
                ("Last Spurts", n(s.total_last_spurts)),
                ("Energy Drinks", n(s.total_energy_drinks)),
                ("Goddess Halos", n(s.total_goddess_halos)),
                ("Spikes dodged", n(s.total_spikes_dodged)),
                ("Chat messages", n(s.total_chat_messages)),
                ("Superchat money", money(s.total_superchat_money)),
            ],
        },
        Section {
            title: "GACHA & COLLECTION",
            rows: vec![
                ("Pulls", n(s.total_pulls)),
                ("Oshi 10x pulls", n(s.total_oshi_ten_pulls)),
                ("Characters owned", of(owned_chars, total_chars)),
                ("Characters at LV.MAX", of(lv_max, total_chars)),
                ("Cosmetics owned", of(owned_cosmetics, total_cosmetics)),
                ("Tracks owned", of(owned_bgms, bgms.len() as u32)),
                (
                    "Milestones done",
                    of(
                        s.unlocked_achievements.len() as u32,
                        content::achievements().len() as u32,
                    ),
                ),
            ],
        },
        Section {
            title: "EVENTS CLEARED",
            rows: EVENT_KINDS
                .iter()
                .map(|k| {
                    let cleared = count(&s.events_cleared, k.id());
                    let seen = count(&s.events_seen, k.id());
                    (k.label(), of(cleared, seen))
                })
                .collect(),
        },
    ]
}

pub struct Stats {
    scroll: Scroll,
    sections: Vec<Section>,
    content_h: f32,
}

impl Stats {
    /// Rows are formatted once here, so the playtime rows show the time on entry.
    pub fn new(cx: &Ctx) -> Stats {
        let sections = sections(&cx.save, cx.previous_launch_unix);
        let content_h = sections.iter().map(|s| s.height() + GAP).sum::<f32>() + GAP;
        Stats {
            scroll: Scroll::default(),
            sections,
            content_h,
        }
    }

    pub fn frame(&mut self, cx: &mut Ctx) -> Nav {
        let keys = cx.input.keys;
        if keys.back {
            return Nav::To(Dest::MainMenu);
        }
        if keys.up {
            self.scroll.offset -= ROW_H * 3.0;
        } else if keys.down {
            self.scroll.offset += ROW_H * 3.0;
        }
        let (input, dt) = (cx.input, cx.dt);
        self.scroll.update(&input, VIEW, self.content_h, dt);

        widgets::screen_bg(cx);
        let mut y = VIEW.y + GAP - self.scroll.offset;
        for section in &self.sections {
            let h = section.height();
            if y + h >= VIEW.y && y <= VIEW.y + VIEW.h {
                draw_section(cx, section, Rect::new(CARD_X, y, CARD_W, h));
            }
            y += h + GAP;
        }
        widgets::mask_outside(VIEW);
        widgets::scrollbar(VIEW, self.scroll.offset, self.content_h);
        widgets::header(cx, "STATS", 22.0);
        if widgets::back_button(cx) {
            return Nav::To(Dest::MainMenu);
        }
        Nav::Stay
    }
}

fn draw_section(cx: &Ctx, section: &Section, r: Rect) {
    let f = &cx.fonts;
    render::panel(r);
    render::draw_text(
        &f.bold,
        section.title,
        16.0,
        v2(r.x + 14.0, r.y + 12.0),
        pal::INK,
        Align::Left,
        None,
    );
    let mut y = r.y + TITLE_H;
    for (label, value) in &section.rows {
        render::fill_rect(
            Rect::new(r.x + 14.0, y, r.w - 28.0, 1.0),
            pal::with_alpha(pal::MUTED, 0.3),
        );
        render::draw_text(
            &f.regular,
            label,
            13.0,
            v2(r.x + 14.0, y + 7.0),
            pal::MUTED,
            Align::Left,
            None,
        );
        render::draw_text(
            &f.bold,
            value,
            13.0,
            v2(r.x + r.w - 14.0, y + 7.0),
            pal::INK,
            Align::Right,
            None,
        );
        y += ROW_H;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row<'a>(sections: &'a [Section], label: &str) -> &'a str {
        sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|(l, _)| *l == label)
            .map(|(_, v)| v.as_str())
            .unwrap_or_else(|| panic!("no row {label}"))
    }

    #[test]
    fn rows_format_the_save() {
        let mut save = SaveData {
            best_height_m: 12_345,
            best_run_seconds: 125,
            best_superchat: 1_500,
            total_runs: 42,
            ..SaveData::default()
        };
        save.events_seen.insert("money_rush".into(), 5);
        save.events_cleared.insert("money_rush".into(), 3);
        let s = sections(&save, 0);
        assert_eq!(row(&s, "First launch"), "Unknown");
        assert_eq!(row(&s, "Last launch"), "This one");
        assert_eq!(row(&s, "Highest climb"), "12,345m");
        assert_eq!(row(&s, "Longest stream"), "2:05");
        assert_eq!(row(&s, "Biggest superchat"), format!("{COIN}1,500"));
        assert_eq!(row(&s, "Streams"), "42");
        assert_eq!(row(&s, "MONEY RUSH"), "3 / 5");
        assert_eq!(row(&s, "STREAM RAID"), "0 / 0");
    }

    #[test]
    fn playtime_rows() {
        let save = SaveData {
            first_launch_unix: 1_735_689_599,
            seconds_in_game: 7_500,
            seconds_in_menu: 432,
            ..SaveData::default()
        };
        let s = sections(&save, 951_782_400);
        assert_eq!(row(&s, "First launch"), datetime(1_735_689_599));
        assert_eq!(row(&s, "Last launch"), datetime(951_782_400));
        assert_eq!(row(&s, "Time in game"), "2h 05m");
        assert_eq!(row(&s, "Time in menus"), "7m 12s");
        assert_eq!(row(&s, "Total time"), "2h 12m");
        assert_eq!(playtime(40), "40s");
    }

    #[test]
    fn dates_use_the_device_offset_or_say_utc() {
        assert_eq!(format_datetime(1_735_689_599, None), "2024-12-31 23:59 UTC");
        assert_eq!(format_datetime(1_735_689_599, Some(0)), "2024-12-31 23:59");
        assert_eq!(
            format_datetime(1_735_689_599, Some(3_600)),
            "2025-01-01 00:59"
        );
        assert_eq!(
            format_datetime(1_735_689_599, Some(-5 * 3_600)),
            "2024-12-31 18:59"
        );
        assert_eq!(
            format_datetime(951_782_400, Some(19_800)),
            "2000-02-29 05:30"
        );
    }

    #[test]
    fn every_event_kind_has_a_row() {
        let s = sections(&SaveData::default(), 0);
        let events = s.iter().find(|s| s.title == "EVENTS CLEARED").unwrap();
        assert_eq!(events.rows.len(), EVENT_KINDS.len());
    }
}
