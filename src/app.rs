//! App entry: loading screen while audio pre-renders, then the main loop (variable-rate
//! rendering, fixed 60 Hz gameplay steps) driving the screen state machine (DESIGN §5.1).
//! Saves per DESIGN §9: screens persist on pulls/purchases/equips/run end; settings sliders
//! are flushed once the pointer is released; everything is flushed on quit.

use macroquad::input::{is_quit_requested, prevent_quit};
use macroquad::time::get_time;
use macroquad::window::next_frame;

use std::path::PathBuf;

use macroquad::texture::get_screen_data;

use crate::audio::{AudioSystem, LoadProgress};
use crate::economy;
use crate::game::events::DebugEvent;
use crate::render::{self, Align, Fonts, palette as pal, v2};
use crate::rng::Rng;
use crate::save::{self, SaveData};
use crate::ui::achievements::Achievements;
use crate::ui::char_select::CharSelect;
use crate::ui::gacha::Gacha;
use crate::ui::jukebox::Jukebox;
use crate::ui::main_menu::MainMenu;
use crate::ui::play::Play;
use crate::ui::play::RunIntro;
use crate::ui::settings::Settings;
use crate::ui::stats::Stats;
use crate::ui::title::Title;
use crate::ui::wardrobe::Wardrobe;
use crate::ui::{Ctx, Dest, Nav, widgets};

pub const STEP: f32 = 1.0 / 60.0;
/// Most fixed steps per rendered frame (avoids a spiral of death after a hitch).
pub const MAX_STEPS: u32 = 5;
/// A frame gap this long means the app was suspended / lost focus: auto-pause the run.
const SUSPEND_GAP: f32 = 0.5;

/// Screens `--screen-shot <name> <png>` can capture.
pub const SHOT_SCREENS: [&str; 35] = [
    "title",
    "main_menu",
    "char_select",
    "char_select_locked",
    "gacha",
    "gacha_page2",
    "gacha_stage",
    "gacha_preview",
    "gacha_preview_5",
    "gacha_preview_skin",
    "gacha_results",
    "wardrobe",
    "jukebox",
    "achievements",
    "stats",
    "settings",
    "settings_debug",
    "play",
    "play_demo",
    "play_superchat",
    "play_doomed",
    "play_death_fall",
    "play_death_enemy",
    "play_superstar",
    "play_stage_line",
    "play_stage_bubble",
    "play_stage_clear",
    "play_stage_reveal",
    "play_stage_2",
    "play_worlds_end",
    "game_over",
    "icons",
    "game_over_pb",
    "wardrobe_backgrounds",
    "wardrobe_platforms",
];
/// Frames rendered before a capture (the 10-pull flip needs ~1.8 s to settle).
const SHOT_FRAMES: u32 = 60;
const SHOT_FRAMES_GACHA: u32 = 150;

/// Fixed-timestep accumulator.
#[derive(Clone, Copy, Debug, Default)]
pub struct FixedStep {
    acc: f32,
}

impl FixedStep {
    /// Add frame time; returns how many `STEP`s to simulate now.
    pub fn advance(&mut self, dt: f32) -> u32 {
        self.acc += dt.max(0.0);
        let mut steps = (self.acc / STEP).floor() as u32;
        if steps > MAX_STEPS {
            steps = MAX_STEPS;
            self.acc = 0.0;
        } else {
            self.acc -= steps as f32 * STEP;
        }
        steps
    }

    pub fn reset(&mut self) {
        self.acc = 0.0;
    }
}

enum Screen {
    Title(Title),
    MainMenu(MainMenu),
    Play,
    CharSelect(CharSelect),
    Gacha(Box<Gacha>),
    Jukebox(Jukebox),
    Wardrobe(Wardrobe),
    Achievements(Achievements),
    Stats(Stats),
    Settings(Settings),
}

struct App {
    screen: Screen,
    /// The run in progress; kept while visiting Settings from the pause menu.
    play: Option<Play>,
    fixed: FixedStep,
    /// `--screen-shot icons`: draw the icon QA sheet instead of a screen.
    shot_icons: bool,
    /// `--banner-shot`: step the demo run and draw it as a rotated wide banner.
    shot_banner: bool,
}

impl App {
    fn frame(&mut self, cx: &mut Ctx) -> Nav {
        if self.shot_icons {
            render::icons::draw_qa_sheet(&cx.fonts, cx.time);
            return Nav::Stay;
        }
        if self.shot_banner {
            let Some(play) = &mut self.play else {
                return Nav::To(Dest::MainMenu);
            };
            let steps = if play.is_running() {
                self.fixed.advance(cx.dt)
            } else {
                self.fixed.reset();
                0
            };
            play.advance(cx, steps);
            play.draw_banner(cx);
            return Nav::Stay;
        }
        match &mut self.screen {
            Screen::Title(s) => s.frame(cx),
            Screen::MainMenu(s) => s.frame(cx),
            Screen::Play => {
                let Some(play) = &mut self.play else {
                    return Nav::To(Dest::MainMenu);
                };
                let steps = if play.is_running() {
                    self.fixed.advance(cx.dt)
                } else {
                    self.fixed.reset();
                    0
                };
                play.frame(cx, steps)
            }
            Screen::CharSelect(s) => s.frame(cx),
            Screen::Gacha(s) => s.frame(cx),
            Screen::Jukebox(s) => s.frame(cx),
            Screen::Wardrobe(s) => s.frame(cx),
            Screen::Achievements(s) => s.frame(cx),
            Screen::Stats(s) => s.frame(cx),
            Screen::Settings(s) => s.frame(cx),
        }
    }

    /// Screens where the global now-playing chip is shown (owner request).
    fn now_playing_visible(&self) -> bool {
        !self.shot_banner && matches!(self.screen, Screen::MainMenu(_) | Screen::Play)
    }

    fn go(&mut self, cx: &mut Ctx, dest: Dest) {
        cx.flush();
        cx.input.pointer.consume();
        let keep_run = matches!(dest, Dest::ResumeRun | Dest::Settings { from_pause: true });
        if !keep_run && let Some(mut play) = self.play.take() {
            cx.chat_memory = play.take_chat_memory();
        }
        self.screen = match dest {
            Dest::NewRun(intro) => {
                self.fixed.reset();
                self.play = Some(Play::new(cx, intro));
                Screen::Play
            }
            Dest::ResumeRun if self.play.is_some() => {
                self.fixed.reset();
                Screen::Play
            }
            Dest::Settings { from_pause } => {
                Screen::Settings(Settings::new(from_pause && self.play.is_some()))
            }
            Dest::Title => Screen::Title(Title),
            Dest::CharSelect => Screen::CharSelect(CharSelect::default()),
            Dest::Gacha => Screen::Gacha(Box::default()),
            Dest::Jukebox => Screen::Jukebox(Jukebox::default()),
            Dest::Wardrobe => Screen::Wardrobe(Wardrobe::default()),
            Dest::Achievements => Screen::Achievements(Achievements::default()),
            Dest::Stats => Screen::Stats(Stats::new(cx)),
            Dest::MainMenu | Dest::ResumeRun => Screen::MainMenu(MainMenu::default()),
        };
        if self.play.is_none() {
            cx.play_menu_bgm();
        }
    }

    /// Jump straight to a `SHOT_SCREENS` entry with deterministic state. `skin` (from
    /// `--skin <id>`) equips that platform skin for the capture and, for `play`, swaps in
    /// the fixed glass-comparison pad row. `background` (from `--background <id>`) equips
    /// that background for run captures.
    fn enter_shot(
        &mut self,
        cx: &mut Ctx,
        name: &str,
        skin: Option<&str>,
        background: Option<&str>,
    ) {
        cx.rng = Rng::new(0x0511_4057);
        cx.subtitle = crate::content::copy::subtitles().next().unwrap_or_default();
        if let Some(id) = skin {
            cx.save.unlock(id);
            cx.save.equip(id);
        }
        if let Some(id) = background {
            cx.save.unlock(id);
            cx.save.equip(id);
        }
        match name {
            "main_menu" => {
                self.go(cx, Dest::MainMenu);
                if let Screen::MainMenu(m) = &mut self.screen {
                    m.shot_bubble();
                }
            }
            "char_select" => self.go(cx, Dest::CharSelect),
            "char_select_locked" => {
                self.go(cx, Dest::CharSelect);
                if let Screen::CharSelect(s) = &mut self.screen {
                    s.focus_locked(&cx.save);
                }
            }
            "gacha" => self.go(cx, Dest::Gacha),
            "gacha_page2" => {
                self.go(cx, Dest::Gacha);
                if let Screen::Gacha(g) = &mut self.screen {
                    g.show_page(1);
                }
            }
            "gacha_stage" => {
                self.go(cx, Dest::Gacha);
                if let Screen::Gacha(g) = &mut self.screen {
                    g.show_stage();
                }
            }
            "gacha_preview" => {
                self.go(cx, Dest::Gacha);
                if let Screen::Gacha(g) = &mut self.screen {
                    g.shot_preview(cx, "twin_wan", false);
                }
            }
            "gacha_preview_5" => {
                self.go(cx, Dest::Gacha);
                if let Screen::Gacha(g) = &mut self.screen {
                    g.shot_preview(cx, "twin_wan", true);
                }
            }
            "gacha_preview_skin" => {
                self.go(cx, Dest::Gacha);
                if let Screen::Gacha(g) = &mut self.screen {
                    g.shot_preview(cx, skin.unwrap_or("sketchbook_mint"), false);
                }
            }
            "gacha_results" => {
                self.go(cx, Dest::Gacha);
                cx.save.money = cx.save.money.max(economy::TEN_PULL_PRICE);
                if let Screen::Gacha(g) = &mut self.screen {
                    g.do_pull(cx, economy::Banner::Oshi, 10);
                }
            }
            "wardrobe" => self.go(cx, Dest::Wardrobe),
            "wardrobe_backgrounds" => {
                self.go(cx, Dest::Wardrobe);
                if let Screen::Wardrobe(s) = &mut self.screen {
                    s.focus_tab(&cx.save, 3);
                }
            }
            "wardrobe_platforms" => {
                self.go(cx, Dest::Wardrobe);
                if let Screen::Wardrobe(s) = &mut self.screen {
                    s.focus_tab(&cx.save, 2);
                }
            }
            "jukebox" => {
                // Own a few extra tracks so the shuffle checkboxes show. Shuffle stays
                // OFF to match the screen the user sees first.
                for id in ["schale_coffee_break", "hollow_cassette", "turf_final_spurt"] {
                    cx.save.unlock(id);
                }
                cx.save.set_in_shuffle("hollow_cassette", false);
                self.go(cx, Dest::Jukebox);
            }
            "achievements" => self.go(cx, Dest::Achievements),
            "stats" => {
                let s = &mut cx.save;
                s.best_height_m = 3_480;
                s.best_run_seconds = 412;
                s.best_viewers = 18_250;
                s.best_combo = 96;
                s.total_runs = 57;
                s.total_enemies_defeated = 213;
                s.total_pulls = 140;
                s.events_seen.insert("money_rush".into(), 9);
                s.events_cleared.insert("money_rush".into(), 7);
                s.first_launch_unix = 1_764_000_000;
                s.last_launch_unix = 1_766_000_000;
                s.seconds_in_game = 15_420;
                s.seconds_in_menu = 2_310;
                cx.previous_launch_unix = 1_765_900_000;
                self.go(cx, Dest::Stats);
            }
            "settings" => self.go(cx, Dest::Settings { from_pause: false }),
            "settings_debug" => {
                self.go(cx, Dest::Settings { from_pause: false });
                if let Screen::Settings(s) = &mut self.screen {
                    s.shot_debug();
                }
            }
            "icons" => self.shot_icons = true,
            "play" | "play_demo" | "play_superchat" | "play_doomed" | "play_death_fall"
            | "play_death_enemy" | "play_superstar" | "game_over" | "game_over_pb"
            | "play_stage_line" | "play_stage_bubble" | "play_stage_clear"
            | "play_stage_reveal" | "play_stage_2" | "play_worlds_end" => {
                self.go(cx, Dest::NewRun(RunIntro::None));
                if let Some(play) = &mut self.play {
                    // Captures (and the banner, which boots this run) keep the RGB hype
                    // treatment off; `play_superchat` switches it on at level 9 below.
                    play.set_hype_rgb(false);
                    // The remaining capture frames add another second of play.
                    if name == "play_demo" {
                        play.shot_demo(cx);
                    } else if name == "play_superchat" {
                        play.shot_superchat();
                    } else if name == "play" && skin.is_some() {
                        play.shot_glass_row();
                        play.shot_chat();
                        play.shot_superchats();
                    } else if let Some((m, shift_t)) = match name {
                        "play_stage_line" => Some((2455, None)),
                        "play_stage_bubble" => Some((2499, Some(0.3))),
                        "play_stage_clear" => Some((2499, Some(1.45))),
                        "play_stage_reveal" => Some((2499, Some(2.75))),
                        "play_stage_2" => Some((3000, None)),
                        "play_worlds_end" => Some((5600, None)),
                        _ => None,
                    } {
                        play.shot_stage(m, shift_t);
                    } else if let Some(anim) = match name {
                        "play_death_fall" => Some(crate::game::DeathAnim::Fall),
                        "play_death_enemy" => Some(crate::game::DeathAnim::Enemy),
                        _ => None,
                    } {
                        play.shot_death(anim);
                    } else if name == "play_doomed" {
                        play.simulate(cx, 30, false);
                        play.shot_doomed();
                    } else if name == "play_superstar" {
                        play.shot_superstar(cx);
                    } else if name == "play" {
                        play.simulate(cx, 90, false);
                        play.shot_chat();
                        play.simulate(cx, 30, false);
                        play.shot_superchats();
                    } else if name == "game_over_pb" {
                        play.shot_game_over(cx, 2600, true);
                    } else {
                        play.shot_game_over(cx, 4000, false);
                    }
                }
            }
            _ => {}
        }
    }
}

fn draw_loading(fonts: &Fonts, t: f32, progress: Option<LoadProgress>) {
    render::begin_logical(v2(0.0, 0.0));
    render::draw_background(0.0, 0.0, t);
    render::draw_text(
        &fonts.bold,
        crate::content::copy::TITLE,
        34.0,
        v2(240.0, 340.0),
        pal::INK,
        Align::Center,
        Some((pal::MONEY, 2.0)),
    );
    if let Some(p) = progress {
        // DESIGN §14.6, only while bundled/recorded tracks are queued.
        let line = format!("Rendering MIDI tracks... {}/{}", p.done, p.total);
        render::draw_text(
            &fonts.bold,
            &line,
            13.0,
            v2(240.0, 400.0),
            pal::MUTED,
            Align::Center,
            None,
        );
    } else {
        render::draw_text(
            &fonts.bold,
            "TUNING THE CHIPTUNES...",
            13.0,
            v2(240.0, 400.0),
            pal::MUTED,
            Align::Center,
            None,
        );
    }
}

/// The game. Desktop: `Window::from_config(conf, app::run(force_unlock, debug_event))`.
/// `force_unlock` is the `--force-unlock` flag: every item reads as unlocked and
/// money reads as a pinned amount for this session only; nothing is persisted.
/// `debug_event` is the `--event <kind>` debug flag: the run forces the event cycle,
/// implies force-unlock and never saves. `debug_height` is the `--height <m>` debug
/// flag: every run starts at that height, with the same debug rules.
pub async fn run(force_unlock: bool, debug_event: Option<DebugEvent>, debug_height: Option<u32>) {
    run_app(None, force_unlock, debug_event, debug_height).await;
}

/// Debug capture: boot with a throwaway save (`OSHI_HOP_SAVE` if set, else a fresh
/// save written next to the real one as `shot-save.json`), jump to `screen` (one of
/// `SHOT_SCREENS`), render a fixed number of 1/60 s frames, export `png` and exit.
/// `skin` (`--skin <id>`) equips a platform skin for the capture.
pub async fn run_shot(
    screen: String,
    png: String,
    skin: Option<String>,
    background: Option<String>,
    height: Option<f32>,
) {
    run_app(
        Some(ShotRequest {
            screen,
            png,
            skin,
            background,
            height,
            banner: false,
        }),
        false,
        None,
        None,
    )
    .await;
}

/// Debug capture (`--banner-shot`): boot into the `play_demo` run and render it as a
/// 1280x640 banner (the caller sizes the window) — playfield without HUD, tilted,
/// title logo on top. `skin` / `background` equip as in `run_shot`.
pub async fn run_banner_shot(png: String, skin: Option<String>, background: Option<String>) {
    run_app(
        Some(ShotRequest {
            screen: "play_demo".to_string(),
            png,
            skin,
            background,
            height: None,
            banner: true,
        }),
        false,
        None,
        None,
    )
    .await;
}

/// One capture request: `screen` (a `SHOT_SCREENS` name), `png`, optional `--skin` /
/// `--background` / `--height`, and whether to render as a wide banner.
struct ShotRequest {
    screen: String,
    png: String,
    skin: Option<String>,
    background: Option<String>,
    height: Option<f32>,
    banner: bool,
}

async fn run_app(
    shot: Option<ShotRequest>,
    force_unlock: bool,
    debug_event: Option<DebugEvent>,
    debug_height: Option<u32>,
) {
    prevent_quit();
    let fonts = match Fonts::load() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("font load failed: {e}");
            return;
        }
    };
    for _ in 0..2 {
        draw_loading(&fonts, 0.0, None);
        next_frame().await;
    }
    // The registry must exist before SaveData::load → sanitize resolves ids.
    crate::content::tracks::install_default();
    let mut t = 0.0f32;
    let audio = AudioSystem::load_with(|progress| {
        draw_loading(&fonts, t, Some(progress));
        t += STEP;
    })
    .await;
    let (path, mut data) = match &shot {
        None => {
            let path = save::default_path();
            let data = SaveData::load(&path);
            (path, data)
        }
        Some(_) => shot_save(),
    };
    // Older saves predate a bundled track's or a milestone background's reward.
    economy::grant_registry_achievement_tracks(&mut data);
    economy::grant_missing_achievement_items(&mut data);
    // `--force-unlock` overlays the session only; the flag is serde-skipped and all
    // unlock/money writes no-op, so the flushed save stays exactly as loaded.
    // `--event` implies it and additionally never saves (see `Ctx::flush`).
    let debug = debug_event.is_some() || debug_height.is_some();
    data.force_unlock = force_unlock || debug;
    let mut cx = Ctx::new(fonts, audio, data, path);
    cx.debug_event = debug_event;
    cx.debug_height = debug_height;
    if shot.is_none() {
        // `--force-unlock` would record the milestone while its rewards no-op.
        if !cx.save.force_unlock {
            cx.grant_met_milestones();
        }
        cx.stamp_launch(crate::clock::now_unix_secs());
    }
    let mut app = App {
        screen: Screen::Title(Title),
        play: None,
        fixed: FixedStep::default(),
        shot_icons: false,
        shot_banner: false,
    };
    cx.play_menu_bgm();
    let mut shot_left = 0;
    if let Some(shot) = &shot {
        app.enter_shot(
            &mut cx,
            &shot.screen,
            shot.skin.as_deref(),
            shot.background.as_deref(),
        );
        // Background QA: show a band's look while the capture stays at the floor.
        if let Some(h) = shot.height {
            render::background::set_height_override(Some(h));
        }
        app.shot_banner = shot.banner;
        shot_left = if shot.screen == "gacha_results" {
            SHOT_FRAMES_GACHA
        } else {
            SHOT_FRAMES
        };
    } else if debug {
        // `--event` / `--height` boot straight into gameplay, skipping title and menu.
        app.go(&mut cx, Dest::NewRun(RunIntro::None));
    }

    let mut last = get_time();
    loop {
        let now = get_time();
        let raw_dt = if shot.is_some() {
            STEP
        } else {
            (now - last) as f32
        };
        last = now;
        let dt = raw_dt.clamp(0.0, 0.1);
        cx.dt = dt;
        cx.time += dt;
        if cx.input.poll(cx.time) {
            cx.touch_seen = true;
        }
        if is_quit_requested() {
            cx.flush();
            break;
        }
        if raw_dt > SUSPEND_GAP
            && let Some(play) = &mut app.play
        {
            play.pause();
        }
        cx.shake.update(dt);
        cx.toasts.update(dt);
        cx.audio.update();

        render::begin_logical(cx.shake.offset());
        let nav = app.frame(&mut cx);
        if shot.is_none() {
            cx.track_playtime(matches!(app.screen, Screen::Play));
        }
        // A pending screenshot hides toasts and the chip so only the game is captured.
        let capturing = app.play.as_ref().is_some_and(|p| p.hides_overlays());
        if !capturing {
            cx.toasts.draw(&cx.fonts);
        }
        // Owner request: the now-playing chip floats above every other element
        // (result screen included) on the main menu and during a run, and its tap
        // toggles the master mute.
        if !capturing && app.now_playing_visible() && widgets::now_playing_chip(&cx) {
            cx.toggle_mute();
            cx.input.pointer.consume();
        }
        // Result-screen SAVE/COPY (SHARE/COPY on Android): capture once the whole frame
        // (toasts and the now-playing chip included) is in the framebuffer.
        if let Some(play) = &mut app.play
            && let Some(req) = play.take_shot_request()
        {
            let result = match req.kind {
                crate::shot::ShotKind::Save => crate::shot::save_screenshot(req.height_m),
                crate::shot::ShotKind::Copy => crate::shot::copy_screenshot(req.height_m),
            };
            match result {
                Ok(line) => cx.toasts.push(line, pal::MINT),
                Err(e) => {
                    eprintln!("screenshot: {e}");
                    cx.toasts.push("SCREENSHOT FAILED", pal::DANGER);
                }
            }
        }
        if !cx.input.pointer.down {
            cx.flush();
        }
        if let Some(shot) = &shot {
            shot_left -= 1;
            if shot_left == 0 {
                get_screen_data().export_png(&shot.png);
                println!("saved {}", shot.png);
                break;
            }
        }
        match nav {
            Nav::Stay => {}
            Nav::Quit => {
                cx.flush();
                #[cfg(target_os = "android")]
                crate::android_quit::finish_activity();
                break;
            }
            Nav::To(dest) => app.go(&mut cx, dest),
        }
        next_frame().await;
    }
}

fn shot_save() -> (PathBuf, SaveData) {
    if let Some(p) = std::env::var_os("OSHI_HOP_SAVE").filter(|p| !p.is_empty()) {
        let path = PathBuf::from(p);
        let data = SaveData::load(&path);
        return (path, data);
    }
    let path = save::default_path().with_file_name("shot-save.json");
    let data = SaveData {
        target_oshi: "twin_wan".to_string(),
        ..SaveData::default()
    };
    (path, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_step_accumulates_partial_frames() {
        let mut f = FixedStep::default();
        assert_eq!(f.advance(STEP * 0.6), 0);
        assert_eq!(f.advance(STEP * 0.6), 1);
        assert_eq!(f.advance(STEP * 2.0), 2);
        let mut total = 0;
        for _ in 0..144 {
            total += f.advance(1.0 / 144.0);
        }
        assert!((59..=61).contains(&total), "{total}");
    }

    #[test]
    fn fixed_step_caps_after_a_hitch() {
        let mut f = FixedStep::default();
        assert_eq!(f.advance(1.0), MAX_STEPS);
        assert_eq!(f.advance(0.0), 0);
        f.advance(STEP * 0.9);
        f.reset();
        assert_eq!(f.advance(STEP * 0.5), 0);
    }
}
