//! Stats: read-only drag-scrollable cards of lifetime records and totals from the save.

use macroquad::math::Rect;

use super::widgets;
use super::{Ctx, Dest, Nav, Scroll, character_collection, fmt_thousands, owned_of_kind};
use crate::content;
use crate::game::events::EVENT_KINDS;
use crate::render::{self, Align, palette as pal, v2};
use crate::save::SaveData;

const VIEW: Rect = Rect {
    x: 0.0,
    y: 72.0,
    w: 480.0,
    h: 700.0,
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
    format!("${}", fmt_thousands(n))
}

fn duration(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn of(cur: u32, total: u32) -> String {
    format!("{} / {}", fmt_thousands(cur), fmt_thousands(total))
}

fn sections(s: &SaveData) -> Vec<Section> {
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
    vec![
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
    /// Rows are formatted once here: nothing on this screen changes the save.
    pub fn new(save: &SaveData) -> Stats {
        let sections = sections(save);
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
        let s = sections(&save);
        assert_eq!(row(&s, "Highest climb"), "12,345m");
        assert_eq!(row(&s, "Longest stream"), "2:05");
        assert_eq!(row(&s, "Biggest superchat"), "$1,500");
        assert_eq!(row(&s, "Streams"), "42");
        assert_eq!(row(&s, "MONEY RUSH"), "3 / 5");
        assert_eq!(row(&s, "STREAM RAID"), "0 / 0");
    }

    #[test]
    fn every_event_kind_has_a_row() {
        let s = sections(&SaveData::default());
        let events = s.iter().find(|s| s.title == "EVENTS CLEARED").unwrap();
        assert_eq!(events.rows.len(), EVENT_KINDS.len());
    }
}
