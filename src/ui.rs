//! Menu UI: shared per-frame context, navigation results, toasts and widgets, plus one
//! submodule per screen (DESIGN §5). Every screen is immediate-mode: `frame(&mut Ctx)`
//! reads input, mutates state and draws in one pass, returning a `Nav`.

pub mod achievements;
pub mod char_select;
pub mod gacha;
pub mod input;
pub mod jukebox;
pub mod main_menu;
pub mod nav;
pub mod play;
pub mod settings;
pub mod stats;
pub mod title;
pub mod wardrobe;
pub mod widgets;

use std::path::PathBuf;

use macroquad::color::Color;
use macroquad::math::Rect;

use crate::audio::{AudioSystem, Sfx};
use crate::content::backgrounds as background;
use crate::content::{self, ItemDef, Source};
use crate::economy;
use crate::game::danmaku::ChatMemory;
use crate::game::events::DebugEvent;
use crate::render::{self, Align, Fonts, Shake, palette as pal, v2};
use crate::rng::Rng;
use crate::save::{self, SaveData};

pub use input::{Input, Keys, Pointer};
pub use nav::{Dir, Scroll};

/// Playtime counters mark the save dirty once per this many seconds.
const PLAYTIME_SAVE_EVERY_S: u64 = 30;

/// Add `dt` to `acc`, move its whole seconds into `total`, and report whether
/// `total` crossed a `PLAYTIME_SAVE_EVERY_S` boundary.
fn add_playtime(acc: &mut f32, total: &mut u64, dt: f32) -> bool {
    *acc += dt;
    if *acc < 1.0 {
        return false;
    }
    let whole = acc.floor();
    *acc -= whole;
    let before = *total;
    *total += whole as u64;
    before / PLAYTIME_SAVE_EVERY_S != *total / PLAYTIME_SAVE_EVERY_S
}

/// Where a screen wants to go next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Stay,
    To(Dest),
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dest {
    Title,
    MainMenu,
    /// Start a fresh run (PLAY, RESTART, RUN IT BACK) with its intro.
    NewRun(play::RunIntro),
    /// Return to the run in progress (kept paused).
    ResumeRun,
    CharSelect,
    Gacha,
    Jukebox,
    Wardrobe,
    Achievements,
    Stats,
    /// `from_pause`: BACK returns to the paused run instead of the main menu.
    Settings {
        from_pause: bool,
    },
}

/// Shared resources and per-frame state handed to every screen.
pub struct Ctx {
    pub fonts: Fonts,
    pub audio: AudioSystem,
    pub save: SaveData,
    pub save_path: PathBuf,
    pub rng: Rng,
    pub input: Input,
    /// Seconds since start / since last frame.
    pub time: f32,
    pub dt: f32,
    /// Any touch seen this session (Touch HUD `AUTO`, DESIGN §13.3).
    pub touch_seen: bool,
    pub shake: Shake,
    pub toasts: Toasts,
    /// Recently shown danmaku lines; lent to each run so milestones vary between runs.
    pub chat_memory: ChatMemory,
    /// This launch's splash line from `assets/subtitles.md`.
    pub subtitle: &'static str,
    /// `--event <kind>` debug mode: the run forces the event cycle, implies
    /// `--force-unlock`, and never writes the save (see `flush`).
    pub debug_event: Option<DebugEvent>,
    /// `--height <m>`: every run starts this high.
    pub debug_height: Option<u32>,
    /// `last_launch_unix` as loaded, before this session overwrote it; 0 = none.
    pub previous_launch_unix: u64,
    /// Sub-second remainders not yet moved into `seconds_in_game` / `seconds_in_menu`.
    game_time_acc: f32,
    menu_time_acc: f32,
    dirty: bool,
}

impl Ctx {
    pub fn new(fonts: Fonts, audio: AudioSystem, save: SaveData, save_path: PathBuf) -> Ctx {
        let mut rng = Rng::from_time();
        let subtitle = *rng.pick(&content::copy::subtitles().collect::<Vec<_>>());
        let mut cx = Ctx {
            fonts,
            audio,
            save,
            save_path,
            rng,
            input: Input::default(),
            time: 0.0,
            dt: 0.0,
            touch_seen: cfg!(target_arch = "wasm32") && touch_screen(),
            shake: Shake::default(),
            toasts: Toasts::default(),
            chat_memory: ChatMemory::default(),
            subtitle,
            debug_event: None,
            debug_height: None,
            previous_launch_unix: 0,
            game_time_acc: 0.0,
            menu_time_acc: 0.0,
            dirty: false,
        };
        cx.apply_volumes();
        cx
    }

    pub fn sfx(&mut self, s: Sfx) {
        self.audio.play_sfx(s);
    }

    /// Request a save at the next `flush` (cheap; used while dragging sliders).
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Write the save now if anything changed. Errors are logged, never fatal.
    /// Debug sessions (`--event`, `--height`, the settings debug menu) never save progress.
    pub fn flush(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        if self.debug_mode() {
            return;
        }
        if let Err(e) = self.save.save(&self.save_path) {
            eprintln!("save: could not write {}: {e}", self.save_path.display());
        }
    }

    /// Switch this session to debug mode (the settings debug menu), as `--height <m>`
    /// does: every run starts at `height_m`, everything reads unlocked and nothing is
    /// saved from here on. Pending changes are written first, so the save stays as the
    /// player left it.
    pub fn enter_debug(&mut self, height_m: u32) {
        self.flush();
        self.debug_height = Some(height_m);
        self.save.force_unlock = true;
    }

    /// True in an `--event` / `--height` / debug-menu session.
    pub fn debug_mode(&self) -> bool {
        self.debug_event.is_some() || self.debug_height.is_some()
    }

    /// Mark dirty and write immediately (pulls, purchases, equips, run end).
    pub fn persist(&mut self) {
        self.dirty = true;
        self.flush();
    }

    pub fn apply_volumes(&mut self) {
        let s = &self.save;
        self.audio
            .set_volumes(effective_master(s), s.bgm_volume, s.sfx_volume);
    }

    /// Flip the master mute (now-playing chip tap); the slider values stay as set.
    pub fn toggle_mute(&mut self) {
        self.save.muted = !self.save.muted;
        self.sfx(if self.save.muted {
            Sfx::UiMove
        } else {
            Sfx::UiConfirm
        });
        self.apply_volumes();
        self.persist();
    }

    /// Menus loop the equipped BGM (no-op if it is already playing).
    pub fn play_menu_bgm(&mut self) {
        let id = self.save.equipped_bgm.clone();
        self.audio.play_bgm(&id);
    }

    /// Equip an unlocked item with chime + save; locked items buzz. Returns success.
    pub fn try_equip(&mut self, id: &str) -> bool {
        if self.save.equip(id) {
            self.sfx(Sfx::UiConfirm);
            self.persist();
            true
        } else {
            self.sfx(Sfx::UiDenied);
            false
        }
    }

    /// Grant milestones the save already meets but never got, e.g. one added by an
    /// update after its stat was reached. Toasts them; the caller persists.
    pub fn grant_met_milestones(&mut self) {
        let before = self.save.unlocked_achievements.len();
        if !economy::check_achievements(&mut self.save, None).is_empty() {
            self.announce_achievements(before);
            self.dirty = true;
        }
    }

    /// Toast every achievement granted since `before` (count of unlocked achievements).
    pub fn announce_achievements(&mut self, before: usize) {
        let new: Vec<String> = self.save.unlocked_achievements
            [before.min(self.save.unlocked_achievements.len())..]
            .to_vec();
        for id in new {
            if let Some(a) = content::achievement(&id) {
                self.toasts.push(milestone_line(a), pal::GOLD);
                for item in a.reward_items.iter().filter_map(|id| content::item(id)) {
                    self.toasts.push(reward_item_text(item), pal::MINT);
                }
            }
        }
    }
}

/// Short banner notifications (achievements, errors) stacked above the bottom safe margin.
#[derive(Default)]
pub struct Toasts {
    items: Vec<(String, Color, f32)>,
}

pub const TOAST_SECS: f32 = 2.4;

impl Toasts {
    pub fn push(&mut self, text: impl Into<String>, accent: Color) {
        self.items.push((text.into(), accent, TOAST_SECS));
        if self.items.len() > 3 {
            self.items.remove(0);
        }
    }

    pub fn update(&mut self, dt: f32) {
        for t in &mut self.items {
            t.2 -= dt;
        }
        self.items.retain(|t| t.2 > 0.0);
    }

    pub fn draw(&self, fonts: &Fonts) {
        let mut y = 724.0 + render::EXTRA_H;
        for (text, accent, left) in self.items.iter().rev() {
            let a = (left / 0.3).clamp(0.0, 1.0);
            let w = (render::text_width(&fonts.bold, text, 13.0) + 36.0).clamp(160.0, 456.0);
            let r = Rect::new(240.0 - w / 2.0, y, w, 40.0);
            render::pill(
                r,
                pal::fade(pal::INK, 0.92 * a),
                Some((pal::fade(*accent, a), 2.0)),
            );
            let c = pal::fade(pal::WHITE, a);
            render::text_in_rect(&fonts.bold, text, 13.0, r, c);
            y -= 48.0;
        }
    }
}

/// Master volume as heard: 0 while muted, with the saved slider value preserved.
pub fn effective_master(s: &SaveData) -> f32 {
    if s.muted { 0.0 } else { s.master_volume }
}

/// `1420` -> `"1,420"`.
pub fn fmt_thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// (owned, total) for an item kind, for the collection progress bars.
pub fn owned_of_kind(save: &SaveData, kind: content::ItemKind) -> (u32, u32) {
    let total = content::items_of_kind(kind).count() as u32;
    let owned = content::items_of_kind(kind)
        .filter(|d| save.is_unlocked(d.id))
        .count() as u32;
    (owned, total)
}

/// Character roster progress for the main-menu bars: ((own, total), (lv.max, total)).
pub fn character_collection(save: &SaveData) -> ((u32, u32), (u32, u32)) {
    let total = content::items_of_kind(content::ItemKind::Character).count() as u32;
    let mut own = 0;
    let mut lv_max = 0;
    for d in content::items_of_kind(content::ItemKind::Character) {
        if save.is_unlocked(d.id) {
            own += 1;
            if save.character_level(d.id) == content::MAX_CHARACTER_LEVEL {
                lv_max += 1;
            }
        }
    }
    ((own, total), (lv_max, total))
}

/// Origin accent for card borders and overlay accents (display only, never text).
pub fn origin_color(def: &ItemDef) -> Color {
    match content::origin(def) {
        content::Origin::Original => pal::ORIGIN_ORIGINAL,
        content::Origin::Parody => pal::ORIGIN_PARODY,
        content::Origin::Signature => pal::ORIGIN_SIGNATURE,
    }
}

/// Toast/line for a newly unlocked signature item.
pub fn signature_unlock_text(hat_id: &str) -> String {
    let name = content::item(hat_id).map_or("", content::item_name);
    format!("NEW PROP: {}", name.to_uppercase())
}

/// Lock hint for a signature item: "LOCKED - LV.5 <OSHI NAME>".
pub fn signature_lock_text(oshi_id: &str) -> String {
    let name = content::item(oshi_id).map_or("", content::item_name);
    format!(
        "LOCKED - LV.{} {}",
        content::SIGNATURE_COPIES,
        name.to_uppercase()
    )
}

/// `LOCKED - OWN PELI-CAN & CHEN-CHING` for a track unlocked by an oshi set.
pub fn owned_set_lock_text(ids: &[&'static str]) -> String {
    let names: Vec<String> = ids
        .iter()
        .map(|id| {
            content::item(id)
                .map_or(*id, content::item_name)
                .to_uppercase()
        })
        .collect();
    format!("LOCKED - OWN {}", names.join(" & "))
}

/// `MILESTONE: <title>`, plus the money paid when there is any.
pub fn milestone_line(a: &content::AchievementDef) -> String {
    if a.reward_money == 0 {
        format!("MILESTONE: {}", a.title)
    } else {
        format!("MILESTONE: {} +{}{}", a.title, render::COIN, a.reward_money)
    }
}

/// Toast line for an item a milestone just unlocked, naming where to use it.
fn reward_item_text(item: &ItemDef) -> String {
    let name = content::item_name(item);
    match item.kind {
        content::ItemKind::Background => format!("NEW BACKGROUND: {name}! Equip it in WARDROBE."),
        content::ItemKind::Bgm => format!("NEW BGM: {name}! Play it in JUKEBOX."),
        content::ItemKind::Character => format!("NEW OSHI: {name}! Pick it on character select."),
        _ => format!("NEW ITEM: {name}! Equip it in WARDROBE."),
    }
}

/// Lock hint for an item the player does not own (DESIGN §7.1, DESIGN-BACKGROUNDS §6).
pub fn lock_text(def: &ItemDef) -> String {
    use content::copy;
    match (def.kind, def.source) {
        (_, Source::Signature(oshi)) => signature_lock_text(oshi),
        (_, Source::Owns(ids)) => owned_set_lock_text(ids),
        (_, Source::Achievement(id)) => content::achievement(id).map_or_else(
            || copy::LOCKED_MILESTONE.to_string(),
            |a| format!("LOCKED - Milestone: {}", a.title),
        ),
        (content::ItemKind::Character, _) => copy::gacha_line("locked_oshi").to_string(),
        (content::ItemKind::Bgm, _) => copy::gacha_line("locked_bgm").to_string(),
        _ => copy::gacha_line("locked_cosmetic").to_string(),
    }
}

/// How an item was obtained, shown once it is unlocked ("From MERCH BANNER").
/// `None` for items the player starts with.
pub fn obtained_text(def: &ItemDef) -> Option<String> {
    let text = match def.source {
        Source::Default => return None,
        Source::Gacha => {
            let banner = match def.kind {
                content::ItemKind::Character => "OSHI BANNER",
                content::ItemKind::Bgm => "BGM BANNER",
                _ => "MERCH BANNER",
            };
            format!("From {banner}")
        }
        Source::Achievement(id) => match content::achievement(id) {
            Some(a) => format!("From {} milestone", a.title),
            None => "From a milestone".to_string(),
        },
        Source::Signature(oshi) => {
            let name = content::item(oshi).map_or("", content::item_name);
            format!(
                "From LV.{} {}",
                content::SIGNATURE_COPIES,
                name.to_uppercase()
            )
        }
        Source::Owns(ids) => {
            let names: Vec<String> = ids
                .iter()
                .map(|id| {
                    content::item(id)
                        .map_or(*id, content::item_name)
                        .to_uppercase()
                })
                .collect();
            format!("From owning {}", names.join(" & "))
        }
    };
    Some(text)
}

/// Resolve a saved id to the `'static` content id (falls back to `default`).
pub fn static_id(id: &str, default: &'static str) -> &'static str {
    content::item(id).map_or(default, |d| d.id)
}

/// Touch steering mode (DESIGN §13.2), stored as `"zones" | "drag" | "tilt"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Steering {
    Zones,
    Drag,
    Tilt,
}

impl Steering {
    pub fn from_id(s: &str) -> Steering {
        match s {
            "drag" => Steering::Drag,
            "tilt" if tilt_available() => Steering::Tilt,
            _ => Steering::Zones,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Steering::Zones => "zones",
            Steering::Drag => "drag",
            Steering::Tilt => "tilt",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Steering::Zones => "ZONES",
            Steering::Drag => "DRAG",
            Steering::Tilt => "TILT",
        }
    }

    /// Next selectable mode; TILT is skipped when the sensor is unavailable.
    pub fn next(self, tilt: bool) -> Steering {
        match self {
            Steering::Zones => Steering::Drag,
            Steering::Drag if tilt => Steering::Tilt,
            _ => Steering::Zones,
        }
    }
}

/// TILT needs a tilt sensor: Android devices that report one (see `crate::tilt`).
pub fn tilt_available() -> bool {
    crate::tilt::available()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchHud {
    Auto,
    On,
    Off,
}

impl TouchHud {
    pub fn from_id(s: &str) -> TouchHud {
        match s {
            "on" => TouchHud::On,
            "off" => TouchHud::Off,
            _ => TouchHud::Auto,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            TouchHud::Auto => "auto",
            TouchHud::On => "on",
            TouchHud::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TouchHud::Auto => "AUTO",
            TouchHud::On => "ON",
            TouchHud::Off => "OFF",
        }
    }

    pub fn next(self) -> TouchHud {
        match self {
            TouchHud::Auto => TouchHud::On,
            TouchHud::On => TouchHud::Off,
            TouchHud::Off => TouchHud::Auto,
        }
    }
}

impl Ctx {
    pub fn steering(&self) -> Steering {
        Steering::from_id(&self.save.touch_control_mode)
    }

    pub fn touch_hud(&self) -> TouchHud {
        TouchHud::from_id(&self.save.touch_hud_mode)
    }

    /// Touch zone hints: Android or after any touch in `AUTO` (DESIGN §13.3).
    pub fn touch_hud_visible(&self) -> bool {
        match self.touch_hud() {
            TouchHud::On => true,
            TouchHud::Off => false,
            TouchHud::Auto => self.touch_device(),
        }
    }

    /// Android, a touch-first browser, or any session that has seen a touch: keyboard
    /// shortcut hints are hidden there.
    pub fn touch_device(&self) -> bool {
        cfg!(target_os = "android") || self.touch_seen
    }

    /// `keys` on keyboard devices, `touch` on touch devices (see [`Ctx::touch_device`]).
    pub fn hint<'a>(&self, keys: &'a str, touch: &'a str) -> &'a str {
        if self.touch_device() { touch } else { keys }
    }

    /// Record this session's start in the save, keeping the previous one for Stats.
    pub fn stamp_launch(&mut self, now_unix: u64) {
        self.previous_launch_unix = self.save.last_launch_unix;
        if self.save.first_launch_unix == 0 {
            self.save.first_launch_unix = now_unix;
        }
        self.save.last_launch_unix = now_unix;
        self.persist();
    }

    /// Add this frame's `dt` to the in-game or in-menu playtime. Whole seconds move
    /// into the save, which is only marked dirty every `PLAYTIME_SAVE_EVERY_S` so
    /// the counters never cause a write per second on their own.
    pub fn track_playtime(&mut self, in_game: bool) {
        let (acc, total) = if in_game {
            (&mut self.game_time_acc, &mut self.save.seconds_in_game)
        } else {
            (&mut self.menu_time_acc, &mut self.save.seconds_in_menu)
        };
        if add_playtime(acc, total, self.dt) {
            self.dirty = true;
        }
    }

    /// Fresh starter save (Settings > RESET SAVE DATA), written immediately.
    /// The session-only `--force-unlock` flag survives the wipe.
    pub fn wipe_save(&mut self) {
        let force_unlock = self.save.force_unlock;
        self.save = SaveData::default();
        self.save.force_unlock = force_unlock;
        let now = crate::clock::now_unix_secs();
        self.save.first_launch_unix = now;
        self.save.last_launch_unix = now;
        self.previous_launch_unix = 0;
        self.apply_volumes();
        self.persist();
        self.audio.stop_bgm();
        self.play_menu_bgm();
    }

    /// Replace the save with one from a save code (Settings > IMPORT SAVE), written
    /// immediately. This device's own settings stay as they are.
    pub fn import_save(&mut self, mut data: SaveData) {
        data.keep_device_settings(&self.save);
        data.last_launch_unix = crate::clock::now_unix_secs();
        self.save = data;
        economy::grant_registry_achievement_tracks(&mut self.save);
        economy::grant_missing_achievement_items(&mut self.save);
        if !self.save.force_unlock {
            self.grant_met_milestones();
        }
        self.previous_launch_unix = 0;
        self.persist();
        self.audio.stop_bgm();
        self.play_menu_bgm();
    }

    /// Loadout for a new run from the equipped items.
    pub fn loadout(&self) -> crate::game::Loadout {
        let s = &self.save;
        crate::game::Loadout {
            character: static_id(&s.equipped_character, save::DEFAULT_CHARACTER),
            hat: static_id(&s.equipped_hat, save::DEFAULT_HAT),
            trail: static_id(&s.equipped_trail, save::DEFAULT_TRAIL),
            skin: static_id(&s.equipped_platform, save::DEFAULT_PLATFORM),
            background: background::static_id(&s.equipped_background),
            outfit: s.character_outfit(&s.equipped_character),
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn touch_screen() -> bool {
    crate::web::touch_screen()
}

#[cfg(not(target_arch = "wasm32"))]
fn touch_screen() -> bool {
    false
}

/// Small helper: draw a muted centered caption line.
pub fn caption(fonts: &Fonts, s: &str, x: f32, y: f32) {
    render::draw_text(
        &fonts.regular,
        s,
        13.0,
        v2(x, y),
        pal::MUTED,
        Align::Center,
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playtime_keeps_fractions_and_marks_dirty_every_30_s() {
        let (mut acc, mut total) = (0.0_f32, 0_u64);
        let mut dirty_marks = 0;
        for _ in 0..(60 * 61) {
            if add_playtime(&mut acc, &mut total, 1.0 / 60.0) {
                dirty_marks += 1;
            }
        }
        assert!((60..=61).contains(&total), "{total}");
        assert_eq!(dirty_marks, 2);
        assert!(acc < 1.0);
    }

    #[test]
    fn thousands_separators() {
        assert_eq!(fmt_thousands(0), "0");
        assert_eq!(fmt_thousands(999), "999");
        assert_eq!(fmt_thousands(1420), "1,420");
        assert_eq!(fmt_thousands(1234567), "1,234,567");
    }

    #[test]
    fn collection_counts_follow_the_save() {
        let s = SaveData::default();
        let total = content::items_of_kind(content::ItemKind::Character).count() as u32;
        assert_eq!(character_collection(&s), ((1, total), (0, total)));
        assert_eq!(
            owned_of_kind(&s, content::ItemKind::Hat),
            (
                1,
                content::items_of_kind(content::ItemKind::Hat).count() as u32
            )
        );

        let mut s = SaveData::default();
        s.unlock("twin_wan");
        s.level_up_character("twin_wan");
        assert_eq!(character_collection(&s).0, (2, total));
        assert_eq!(character_collection(&s).1, (0, total));
        while s.level_up_character("twin_wan").is_some() {}
        assert_eq!(s.character_level("twin_wan"), content::MAX_CHARACTER_LEVEL);
        assert_eq!(character_collection(&s).1, (1, total));
        // Unowned characters never count as max level even with a stale level entry.
        s.character_levels
            .insert("racco".into(), content::MAX_CHARACTER_LEVEL);
        assert_eq!(character_collection(&s).1, (1, total));
    }

    #[test]
    fn mute_zeroes_the_effective_master_but_keeps_the_slider() {
        let s = SaveData {
            master_volume: 0.8,
            ..SaveData::default()
        };
        assert_eq!(effective_master(&s), 0.8);
        let s = SaveData { muted: true, ..s };
        assert_eq!(effective_master(&s), 0.0);
        assert_eq!(s.master_volume, 0.8);
    }

    #[test]
    fn steering_cycle_skips_unavailable_tilt() {
        assert_eq!(Steering::Zones.next(false), Steering::Drag);
        assert_eq!(Steering::Drag.next(false), Steering::Zones);
        assert_eq!(Steering::Drag.next(true), Steering::Tilt);
        assert_eq!(Steering::Tilt.next(true), Steering::Zones);
        assert_eq!(Steering::from_id("bogus"), Steering::Zones);
        assert_eq!(TouchHud::from_id(TouchHud::Off.id()), TouchHud::Off);
    }

    #[test]
    fn milestone_items_name_their_milestone() {
        use content::copy;
        let s = content::item("streamer_bedroom").unwrap();
        assert_eq!(lock_text(s), "LOCKED - Milestone: Partner Verified");
        let f = content::item("golden_whale_crown").unwrap();
        assert_eq!(lock_text(f), "LOCKED - Milestone: Whale");
        assert_eq!(
            reward_item_text(s),
            "NEW BACKGROUND: Just Chatting Corner! Equip it in WARDROBE."
        );
        let g = content::item("shrine_stairs").unwrap();
        assert_eq!(lock_text(g), copy::gacha_line("locked_cosmetic"));
    }

    #[test]
    fn obtained_text_names_the_source() {
        let m = content::item("streamer_bedroom").unwrap();
        assert_eq!(obtained_text(m).unwrap(), "From Partner Verified milestone");
        let g = content::item("shrine_stairs").unwrap();
        assert_eq!(obtained_text(g).unwrap(), "From MERCH BANNER");
        let hat = content::item("lucky_gems").unwrap();
        assert_eq!(obtained_text(hat).unwrap(), "From LV.5 PEBBO");
    }

    #[test]
    fn lock_text_by_source() {
        use content::copy;
        let s = content::item("twin_wan").unwrap();
        assert_eq!(lock_text(s), copy::gacha_line("locked_oshi"));
        let a = content::item("racco").unwrap();
        assert_eq!(lock_text(a), copy::gacha_line("locked_oshi"));
        let b = content::item("sakura_petals").unwrap();
        assert_eq!(lock_text(b), copy::gacha_line("locked_cosmetic"));
    }

    #[test]
    fn signature_lock_text_names_the_oshi_and_the_copy_count() {
        let hat = content::item("lucky_gems").unwrap();
        assert_eq!(lock_text(hat), "LOCKED - LV.5 PEBBO");
        let lid = content::item("trashcan_lid_hat").unwrap();
        assert_eq!(lock_text(lid), "LOCKED - LV.5 RACCO");
        assert_eq!(signature_unlock_text("x_hair_clip"), "NEW PROP: X CLIP");
    }

    #[test]
    fn origin_color_covers_all_three_origins() {
        assert_eq!(
            origin_color(content::item("sakura_petals").unwrap()),
            pal::ORIGIN_ORIGINAL
        );
        assert_eq!(
            origin_color(content::item("blue_envelope_tears").unwrap()),
            pal::ORIGIN_PARODY
        );
        assert_eq!(
            origin_color(content::item("x_hair_clip").unwrap()),
            pal::ORIGIN_SIGNATURE
        );
    }
}
