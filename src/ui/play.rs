//! Gameplay screen: wraps `GameState`, maps keyboard/mouse/touch to `GameInput`, runs the
//! fixed steps the app hands it, the pause overlay and game over
//! (DESIGN §5.2, §13). Runs pay out via `economy::finish_run` and are saved immediately.

pub mod intro;
pub mod touch;

use macroquad::input::{self as mq, KeyCode, MouseButton, TouchPhase};
use macroquad::math::{Rect, Vec2};

use super::nav::wrap;
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, Steering, fmt_thousands};
use crate::audio::Sfx;
use crate::content::{self, BgmDef, copy};
use crate::economy::{self, RunReward, RunStats};
use crate::game::danmaku::{ChatMemory, Pool};
use crate::game::platforms::{Platform, PlatformKind};
use crate::game::{GameEvent, GameInput, GameState};
use crate::render::{self, Align, COIN, icons, palette as pal, v2};
use crate::rng::Rng;
use crate::save::ChatFrequency;
pub use intro::RunIntro;
use intro::{Cue, Intro};
use touch::{FingerEvent, Phase, TouchControls};

enum State {
    Running,
    Paused { focus: usize },
    Over(Box<GameOver>),
}

struct GameOver {
    reward: RunReward,
    stats: RunStats,
    cause: &'static str,
    focus: usize,
}

pub struct Play {
    game: GameState,
    state: State,
    touch: TouchControls,
    steer: f32,
    drag_x: Option<f32>,
    mouse_was_down: bool,
    /// Set by the result screen's screenshot buttons; the app captures the frame once
    /// the whole frame (toasts, now-playing chip included) is drawn.
    shot_requested: Option<crate::shot::ShotRequest>,
    /// Frames to wait before capturing: the button press frame still drew the chat, so the
    /// capture waits for a frame drawn without it.
    shot_delay: u8,
    /// The countdown before the run, and its words fading after it.
    intro: Option<Intro>,
    /// The run's BGM, picked when the run is created and started by the intro.
    bgm: String,
}

/// Start the run's BGM, its death effects and its BGM chat.
fn start_run_music(cx: &mut Ctx, game: &mut GameState, bgm: &str) {
    cx.audio.play_bgm(bgm);
    game.set_bgm_chat(bgm);
}

/// Pick the run BGM: a random track from the shuffle pool when shuffle is on, else the
/// equipped one. The pool is owned tracks the player did not uncheck (Jukebox).
fn pick_run_bgm(cx: &mut Ctx) -> String {
    let bgms = content::tracks::all_bgms();
    match shuffled_bgm(&cx.save, &bgms, &mut cx.rng) {
        Some(id) => id.to_owned(),
        None => cx.save.equipped_bgm.clone(),
    }
}

/// A random shuffle-pool track, or `None` when shuffle is off or the pool is empty
/// (then the equipped BGM plays unshuffled).
fn shuffled_bgm(
    save: &crate::save::SaveData,
    bgms: &[&BgmDef],
    rng: &mut Rng,
) -> Option<&'static str> {
    if !save.bgm_shuffle {
        return None;
    }
    let pool = shuffle_pool(save, bgms);
    if pool.is_empty() {
        None
    } else {
        Some(*rng.pick(&pool))
    }
}

fn shuffle_pool(save: &crate::save::SaveData, bgms: &[&BgmDef]) -> Vec<&'static str> {
    bgms.iter()
        .filter(|b| save.in_shuffle(b.id))
        .map(|b| b.id)
        .collect()
}

impl Play {
    pub fn new(cx: &mut Ctx, intro: RunIntro) -> Play {
        let seed = (u64::from(cx.rng.next_u32()) << 32) | u64::from(cx.rng.next_u32());
        let mut game = GameState::new(cx.loadout(), seed);
        game.set_debug_event(cx.debug_event);
        if let Some(m) = cx.debug_height {
            game.start_at_height(m);
        }
        game.set_best_m(cx.save.best_height_m);
        game.set_chat(std::mem::take(&mut cx.chat_memory));
        game.set_chat_frequency(ChatFrequency::from_id(&cx.save.chat_frequency).multiplier());
        crate::game::danmaku::warm_glyphs(&cx.fonts);
        crate::game::hud::warm_glyphs(&cx.fonts);
        intro::warm_glyphs(&cx.fonts);
        let bgm = pick_run_bgm(cx);
        // The death effects render during the countdown, not during the first jumps.
        cx.audio.prepare_death_fx(&bgm);
        let drop = game.player.pos.y - game.cam_top - intro::ENTER_Y;
        let intro = Intro::new(intro, drop);
        match &intro {
            // The countdown is silent; the BGM starts with "we are LIVE!".
            Some(intro) => {
                cx.audio.stop_bgm();
                game.set_entrance(intro.player_offset(), intro.player_alpha());
            }
            None => start_run_music(cx, &mut game, &bgm),
        }
        Play {
            game,
            state: State::Running,
            touch: TouchControls::default(),
            steer: 0.0,
            drag_x: None,
            mouse_was_down: false,
            shot_requested: None,
            shot_delay: 0,
            intro,
            bgm,
        }
    }

    /// Run the intro while it holds the run: pause or skip on input, react to its cues.
    /// Returns true while the run must not step yet.
    fn advance_intro(&mut self, cx: &mut Ctx, steps: u32) -> bool {
        let Some(intro) = &mut self.intro else {
            return false;
        };
        let dt = steps as f32 * crate::game::player::DT;
        if !intro.holds_the_run() {
            intro.advance(dt);
            if !intro.visible() {
                self.intro = None;
            }
            return false;
        }
        let keys = cx.input.keys;
        let p = cx.input.pointer;
        let mut cues = Vec::new();
        if keys.back || keys.p || p.tapped(crate::game::hud::PAUSE_RECT) {
            cx.input.keys.back = false;
            cx.input.keys.p = false;
            cx.input.pointer.consume();
            self.pause();
            return true;
        }
        if keys.any() || p.tapped_anywhere() {
            cues.extend(intro.skip());
            cx.input.pointer.consume();
        }
        cues.extend(intro.advance(dt));
        self.game
            .set_entrance(intro.player_offset(), intro.player_alpha());
        let holds = intro.holds_the_run();
        for cue in cues {
            match cue {
                Cue::Tick(_) => cx.sfx(Sfx::UiMove),
                Cue::Play => cx.sfx(Sfx::UiConfirm),
                Cue::Live => {
                    cx.sfx(Sfx::PowerupStart);
                    start_run_music(cx, &mut self.game, &self.bgm);
                }
                Cue::Land => {}
            }
        }
        holds
    }

    /// Take the pending result-screen screenshot request once a clean frame is on screen.
    pub fn take_shot_request(&mut self) -> Option<crate::shot::ShotRequest> {
        if self.shot_delay > 0 {
            self.shot_delay -= 1;
            return None;
        }
        self.shot_requested.take()
    }

    /// A screenshot is pending: the app and result screen leave out the chat comments,
    /// toasts and now-playing chip so the capture shows only the game.
    pub fn hides_overlays(&self) -> bool {
        self.shot_requested.is_some()
    }

    /// A Settings change from the pause menu applies to the run as soon as it resumes.
    fn sync_chat_frequency(&mut self, cx: &Ctx) {
        let m = ChatFrequency::from_id(&cx.save.chat_frequency).multiplier();
        self.game.set_chat_frequency(m);
    }

    /// True while the simulation should advance (not paused, not over).
    pub fn is_running(&self) -> bool {
        matches!(self.state, State::Running)
    }

    /// Enter the pause overlay (Escape, `[||]`, focus loss).
    pub fn pause(&mut self) {
        if self.is_running() {
            self.state = State::Paused { focus: 0 };
            self.touch.clear();
            crate::tilt::stop();
        }
    }

    /// Hand the session's recently used chat lines back before the run is dropped.
    pub fn take_chat_memory(&mut self) -> ChatMemory {
        self.game.take_chat_memory()
    }

    /// Debug capture (`--screen-shot play --skin <id>`): replace the generated field with a
    /// fixed row of normal, glass decoy and break-after-use pads at one height, the camera pinned
    /// at the floor, so the looks can be compared at real in-game scale.
    pub fn shot_glass_row(&mut self) {
        self.state = State::Running;
        let g = &mut self.game;
        g.platforms.clear();
        g.power_ups.clear();
        g.enemies.clear();
        g.cam_top = 0.0;
        let row = [
            PlatformKind::Regular,
            PlatformKind::Regular,
            PlatformKind::BreakImmediately,
            PlatformKind::BreakAfterUse,
        ];
        for (i, kind) in row.into_iter().enumerate() {
            g.platforms
                .push(Platform::new(kind, 87.0 + 102.0 * i as f32, 520.0));
        }
        g.platforms
            .push(Platform::new(PlatformKind::Regular, 240.0, 740.0));
        g.player.pos = Vec2::new(240.0, 740.0);
        g.player.vel = Vec2::ZERO;
    }

    /// Debug capture: fill the danmaku band so screenshots show the chat.
    /// Debug capture (`--screen-shot play_doomed`): empty the world under a player who
    /// just bounced near the top, so the run is doomed for the whole capture window
    /// without hitting the fall line first.
    pub fn shot_doomed(&mut self) {
        self.state = State::Running;
        let g = &mut self.game;
        g.platforms.clear();
        g.power_ups.clear();
        g.enemies.clear();
        g.player.pos = Vec2::new(240.0, g.cam_top + 120.0);
        g.player.vel = Vec2::new(0.0, -400.0);
        g.shot_skip_doomed_delay();
    }

    /// Debug capture (`--screen-shot play_death_fall|play_death_enemy`): the demo stage
    /// with the death animation started, so the capture frames land mid-animation.
    pub fn shot_death(&mut self, anim: crate::game::DeathAnim) {
        self.state = State::Running;
        self.game.shot_demo(1200);
        self.game.shot_death(anim);
    }

    /// Debug capture (`--screen-shot play_stage_*`, `play_worlds_end`): a run at `m`
    /// meters, or the stage transition from there `shift_t` seconds in at capture time.
    pub fn shot_stage(&mut self, m: u32, shift_t: Option<f32>) {
        self.state = State::Running;
        self.game.shot_stage(m, shift_t);
    }

    pub fn shot_chat(&mut self) {
        for pool in [Pool::M1000, Pool::NewPb, Pool::M500] {
            self.game.chat_burst(pool);
        }
    }

    /// Debug capture (`--screen-shot play`): pin a row of tiered superchats so the
    /// capture shows the ticker chips.
    pub fn shot_superchats(&mut self) {
        self.game.shot_superchats();
    }

    /// Captures and the banner keep the RGB hype treatment off entirely.
    pub fn set_hype_rgb(&mut self, on: bool) {
        self.game.set_hype_rgb(on);
    }

    /// Debug capture (`--screen-shot play_superchat`): a superchat mid-coin-throw at
    /// hype-train 9, so one frame shows the thrown coins and the full RGB treatment.
    pub fn shot_superchat(&mut self) {
        self.state = State::Running;
        self.game.shot_height(1800);
        self.game.set_hype_rgb(true);
        self.game.shot_superchat_throw();
    }

    /// `--banner-shot`: the playfield without the HUD bar or ticker, tilted for a
    /// wide social banner with the logo on top.
    pub fn draw_banner(&self, cx: &Ctx) {
        render::banner::draw(&self.game, &cx.fonts, cx.time);
    }

    /// Debug capture (`--screen-shot play_demo`): a mid-run look at ~1,200 m instead of
    /// the floor — camera, player and generated stage at that height, a fresh-pad
    /// combo, live viewers at the height target, milestone chat scrolled in and the
    /// superchat ticker pinned.
    pub fn shot_demo(&mut self, cx: &mut Ctx) {
        self.state = State::Running;
        self.game.shot_demo(1200);
        self.game.set_best_m(1450);
        // One "just passed 1k" burst, as if the run crossed 1,000 m a moment ago.
        self.game.chat_burst(Pool::M1000);
        self.simulate(cx, 75, false);
        self.game.shot_demo_superchats();
    }

    /// Debug capture (`--screen-shot play_superstar`): the demo run with the Superstar
    /// glow, stars and timer on.
    pub fn shot_superstar(&mut self, cx: &mut Ctx) {
        self.state = State::Running;
        self.game.shot_superstar();
        self.game.set_best_m(1450);
        self.game.chat_burst(Pool::Superstar);
        self.simulate(cx, 40, false);
        self.shot_superchats();
    }

    /// Debug capture (`--screen-shot game_over[_pb]`): end the run at `m` meters, with a
    /// new PB when asked, and let the death burst reach mid-scroll before the capture.
    pub fn shot_game_over(&mut self, cx: &mut Ctx, m: u32, pb: bool) {
        self.game.shot_height(m);
        let prior = if pb { 100 } else { m + 500 };
        self.game.set_best_m(prior);
        cx.save.best_height_m = prior;
        self.game.end_chat();
        // Scroll the burst away from the right edge so the capture shows it behind the
        // panel, plus the 60 capture frames that follow.
        for _ in 0..130 {
            self.game.chat_update_after_death(1.0 / 60.0);
        }
        self.finish(cx);
    }

    /// Debug capture (`--screen-shot`): run `steps` input-free fixed steps, then
    /// optionally end the run as if the player had died.
    pub fn simulate(&mut self, cx: &mut Ctx, steps: u32, end_run: bool) {
        for _ in 0..steps {
            if !self.is_running() {
                return;
            }
            self.step(cx);
            if self.game.is_over() {
                self.finish(cx);
            }
        }
        if end_run && self.is_running() {
            self.finish(cx);
        }
    }

    /// Collect this frame's fingers: real touches, or the mouse when no touch is active.
    fn finger_events(&mut self) -> Vec<FingerEvent> {
        let touches = mq::touches();
        let mut out = Vec::new();
        if !touches.is_empty() {
            for t in touches {
                let phase = match t.phase {
                    TouchPhase::Started => Phase::Began,
                    TouchPhase::Stationary | TouchPhase::Moved => Phase::Moved,
                    TouchPhase::Ended => Phase::Ended,
                    TouchPhase::Cancelled => Phase::Cancelled,
                };
                let pos = render::screen_to_logical(touch_point(&t));
                out.push(FingerEvent {
                    id: t.id,
                    phase,
                    pos,
                });
            }
            self.mouse_was_down = false;
            return out;
        }
        let down = mq::is_mouse_button_down(MouseButton::Left);
        let (mx, my) = mq::mouse_position();
        let pos = render::screen_to_logical(Vec2::new(mx, my));
        let phase = match (self.mouse_was_down, down) {
            (false, true) => Some(Phase::Began),
            (true, true) => Some(Phase::Moved),
            (true, false) => Some(Phase::Ended),
            (false, false) => None,
        };
        self.mouse_was_down = down;
        if let Some(phase) = phase {
            out.push(FingerEvent {
                id: touch::MOUSE_ID,
                phase,
                pos,
            });
        }
        out
    }

    /// Map keyboard + pointer input while running.
    fn read_input(&mut self, cx: &mut Ctx) {
        let keys = cx.input.keys;
        if keys.back || keys.p {
            cx.sfx(Sfx::UiMove);
            self.pause();
            // The same key press would reach `pause_frame` this frame and close the menu
            // it just opened.
            cx.input.keys.back = false;
            cx.input.keys.p = false;
            return;
        }
        let events = self.finger_events();
        let out = self.touch.update(&events, cx.steering());
        if out.pause {
            cx.sfx(Sfx::UiMove);
            self.pause();
            return;
        }
        let kd = mq::is_key_down;
        let mut steer = 0.0;
        if kd(KeyCode::Left) || kd(KeyCode::A) {
            steer -= 1.0;
        }
        if kd(KeyCode::Right) || kd(KeyCode::D) {
            steer += 1.0;
        }
        let tilt = if cx.steering() == Steering::Tilt {
            crate::tilt::steer(cx.save.tilt_sensitivity)
        } else {
            None
        };
        if steer != 0.0 {
            self.steer = steer;
            self.drag_x = None;
        } else if let Some(tilt) = tilt {
            self.steer = tilt;
            self.drag_x = None;
        } else {
            self.steer = out.steer;
            self.drag_x = out.drag_x;
        }
    }

    fn step(&mut self, cx: &mut Ctx) {
        let input = GameInput {
            steer: self.steer,
            drag_target_x: self.drag_x,
        };
        for e in self.game.update(&input) {
            match e {
                GameEvent::Sfx(s) => cx.sfx(s),
                GameEvent::SuperchatPaid { amount, hype } => {
                    cx.audio.play_superchat(amount, hype);
                }
                GameEvent::Shake(amp, secs) => cx.shake.trigger(amp, secs),
                GameEvent::DeathStarted => cx.audio.start_death_slowdown(),
                GameEvent::MusicHold => cx.audio.hold_bgm(),
                GameEvent::MusicResume => cx.audio.resume_bgm(),
                GameEvent::MoneyGained(_) | GameEvent::Died => {}
            }
        }
    }

    fn finish(&mut self, cx: &mut Ctx) {
        cx.audio.play_lullaby();
        let stats = self.game.stats();
        // No milestone toasts here: the game over panel lists them, and toasts would
        // stack over its buttons.
        let reward = economy::finish_run(&mut cx.save, &stats);
        cx.persist();
        let cause = copy::death_cause(self.game.death_cause_key());
        self.state = State::Over(Box::new(GameOver {
            reward,
            stats,
            cause,
            focus: 0,
        }));
        self.touch.clear();
        crate::tilt::stop();
        cx.input.pointer.consume();
    }
}

/// Pause and result panels stay centered on the taller canvas.
const PANEL_DY: f32 = render::EXTRA_H / 2.0;

fn overlay_button(i: usize, top: f32) -> Rect {
    Rect::new(110.0, top + i as f32 * 64.0, 260.0, 52.0)
}

/// Screenshot buttons between PULL GACHA and MAIN MENU on the result screen:
/// SAVE + COPY on PC/web, SHARE + COPY on Android.
const N_SHOT_BUTTONS: usize = 2;

/// The result screen's screenshot buttons as (label, icon) pairs, in order.
#[cfg(target_os = "android")]
fn shot_buttons() -> [(&'static str, widgets::IconFn<'static>); N_SHOT_BUTTONS] {
    [
        ("SHARE", &|c, s, col| icons::share(c, s, col)),
        ("COPY", &|c, s, col| icons::clipboard(c, s, col)),
    ]
}

/// The result screen's screenshot buttons as (label, icon) pairs, in order.
#[cfg(not(target_os = "android"))]
fn shot_buttons() -> [(&'static str, widgets::IconFn<'static>); N_SHOT_BUTTONS] {
    [
        ("SAVE", &|c, s, col| icons::camera(c, s, col)),
        ("COPY", &|c, s, col| icons::clipboard(c, s, col)),
    ]
}

impl Play {
    /// The simulation part of `frame`: sync settings, read input, run `steps` fixed
    /// updates. Split out so `--banner-shot` can step the run and draw the banner
    /// instead of the play screen.
    pub fn advance(&mut self, cx: &mut Ctx, steps: u32) {
        if self.is_running() && self.advance_intro(cx, steps) {
            return;
        }
        if self.is_running() {
            self.sync_chat_frequency(cx);
            self.read_input(cx);
            for _ in 0..steps {
                if !self.is_running() {
                    break;
                }
                self.step(cx);
                if self.game.is_over() {
                    self.finish(cx);
                }
            }
        }
    }

    /// One rendered frame; `steps` fixed 1/60 s updates were accumulated by the app.
    pub fn frame(&mut self, cx: &mut Ctx, steps: u32) -> Nav {
        self.advance(cx, steps);
        cx.audio.set_jingle(self.game.jingle());
        self.game.draw(&cx.fonts, cx.touch_hud_visible());
        if let Some(intro) = &self.intro
            && intro.visible()
        {
            intro.draw(&cx.fonts);
        }
        match &self.state {
            State::Running => Nav::Stay,
            State::Paused { .. } => self.pause_frame(cx),
            State::Over(_) => self.over_frame(cx),
        }
    }

    fn pause_frame(&mut self, cx: &mut Ctx) -> Nav {
        let State::Paused { focus } = &mut self.state else {
            return Nav::Stay;
        };
        let keys = cx.input.keys;
        let n = copy::PAUSE_ITEMS.len();
        if keys.up || keys.down {
            *focus = wrap(*focus, n, if keys.up { -1 } else { 1 });
            cx.sfx(Sfx::UiMove);
        }
        let mut choice = if keys.confirm() { Some(*focus) } else { None };
        if keys.back || keys.p {
            choice = Some(0);
        }
        widgets::dim(0.55);
        let card = Rect::new(70.0, 210.0 + PANEL_DY, 340.0, 380.0);
        render::panel(card);
        widgets::header(cx, copy::PAUSE_TITLE, 236.0 + PANEL_DY);
        let h = format!("{}m", fmt_thousands(self.game.height_m()));
        super::caption(&cx.fonts, &h, 240.0, 270.0 + PANEL_DY);
        let cur = *focus;
        for (i, label) in copy::PAUSE_ITEMS.iter().enumerate() {
            let style = if i == 0 {
                Style::Primary
            } else {
                Style::Normal
            };
            if widgets::button(
                cx,
                overlay_button(i, 310.0 + PANEL_DY),
                label,
                style,
                i == cur,
            ) {
                choice = Some(i);
            }
        }
        let Some(c) = choice else {
            return Nav::Stay;
        };
        if let State::Paused { focus } = &mut self.state {
            *focus = c;
        }
        cx.sfx(Sfx::UiConfirm);
        cx.input.pointer.consume();
        match c {
            0 => {
                self.state = State::Running;
                self.mouse_was_down = mq::is_mouse_button_down(MouseButton::Left);
                Nav::Stay
            }
            1 => Nav::To(Dest::NewRun(RunIntro::Short)),
            2 => Nav::To(Dest::Settings { from_pause: true }),
            _ => Nav::To(Dest::MainMenu),
        }
    }

    fn over_frame(&mut self, cx: &mut Ctx) -> Nav {
        let State::Over(go) = &mut self.state else {
            return Nav::Stay;
        };
        let keys = cx.input.keys;
        // PC/web get SAVE + COPY, Android SHARE + COPY (plus RUN IT BACK, PULL GACHA,
        // MAIN MENU around them).
        let n = 3 + N_SHOT_BUTTONS;
        if keys.up || keys.down {
            go.focus = wrap(go.focus, n, if keys.up { -1 } else { 1 });
            cx.sfx(Sfx::UiMove);
        }
        let mut choice = if keys.confirm() { Some(go.focus) } else { None };
        if keys.r {
            choice = Some(0);
        }
        if keys.back {
            choice = Some(n - 1);
        }
        self.game.chat_update_after_death(cx.dt);
        let go = &**go;
        widgets::dim(0.5);
        let card = Rect::new(50.0, 116.0 + PANEL_DY, 380.0, 624.0);
        let border = if go.reward.new_best {
            pal::GOLD
        } else {
            pal::INK
        };
        render::panel_colored(card, pal::CARD, border);
        let f = cx.fonts.clone();
        let (title, tc) = if go.reward.new_best {
            ("NEW PERSONAL BEST!", pal::rgb(0xCA8A04))
        } else {
            ("STREAM ENDED!", pal::INK)
        };
        render::draw_text(
            &f.bold,
            title,
            22.0,
            v2(240.0, 144.0 + PANEL_DY),
            tc,
            Align::Center,
            None,
        );
        let h = format!("{} m", fmt_thousands(go.stats.height_m));
        render::draw_text(
            &f.bold,
            &h,
            34.0,
            v2(240.0, 186.0 + PANEL_DY),
            pal::INK,
            Align::Center,
            None,
        );
        let row = |label: &str, value: String, y: f32, c| {
            let y = y + PANEL_DY;
            render::draw_text(&f.bold, label, 16.0, v2(84.0, y), c, Align::Left, None);
            render::draw_text(&f.bold, &value, 16.0, v2(396.0, y), c, Align::Right, None);
        };
        row(
            "MONEY GAINED:",
            format!("+{COIN}{}", go.stats.superchat_money),
            264.0,
            pal::MONEY,
        );
        row(
            "TOP VIEWERS:",
            fmt_thousands(go.stats.peak_viewers),
            290.0,
            pal::INK,
        );
        row(
            "TOP SUPERCHAT:",
            format!("+{COIN}{}", go.stats.top_superchat),
            316.0,
            pal::INK,
        );
        row(
            "SUPERCHATS:",
            format!("{}", go.stats.superchats),
            342.0,
            pal::INK,
        );
        row(
            "CHAT MESSAGES:",
            format!("{}", go.stats.chat_messages),
            368.0,
            pal::INK,
        );
        let combo = if go.reward.combo_pb {
            format!("{} (PB!)", go.stats.max_combo)
        } else {
            go.stats.max_combo.to_string()
        };
        row("MAX COMBO:", combo, 394.0, pal::INK);
        let train = if go.reward.hype_train_pb {
            format!("{} (PB!)", go.stats.max_hype_train)
        } else {
            go.stats.max_hype_train.to_string()
        };
        row("MAX HYPE TRAIN:", train, 420.0, pal::INK);
        render::fill_rect(
            Rect::new(84.0, 440.0 + PANEL_DY, 312.0, 2.0),
            pal::CARD_SHADOW,
        );
        let mut y = 452.0 + PANEL_DY;
        for a in go.reward.achievements.iter().take(3) {
            let t = super::milestone_line(a);
            render::draw_text(
                &f.bold,
                &t,
                13.0,
                v2(240.0, y),
                pal::rgb(0xCA8A04),
                Align::Center,
                None,
            );
            y += 20.0;
        }
        let extra = go.reward.achievements.len().saturating_sub(3);
        if extra > 0 {
            let t = format!("+{extra} MORE MILESTONES");
            render::draw_text(
                &f.bold,
                &t,
                11.0,
                v2(240.0, y),
                pal::rgb(0xCA8A04),
                Align::Center,
                None,
            );
        }
        // Under the height, above the stats: the milestone list below can grow to the
        // buttons.
        super::caption(&f, go.cause, 240.0, 236.0 + PANEL_DY);

        let money = cx.save.money();
        let pull_style = if money >= economy::SINGLE_PULL_PRICE {
            Style::Gold
        } else {
            Style::Normal
        };
        let shot_buttons = shot_buttons();
        let mut labels: Vec<(String, Style)> = vec![
            ("RUN IT BACK".to_string(), Style::Primary),
            (
                format!("PULL GACHA ({COIN}{})", fmt_thousands(money)),
                pull_style,
            ),
        ];
        labels.extend(
            shot_buttons
                .iter()
                .map(|(label, _)| (label.to_string(), Style::Normal)),
        );
        labels.push(("MAIN MENU".to_string(), Style::Normal));
        let height_m = go.stats.height_m;
        // Buttons under the milestone list, inside the card (bottom 740): four 48 px
        // rows; the screenshot buttons share one row, side by side.
        let (top, step, bh) = (528.0 + PANEL_DY, 54.0, 48.0);
        for (i, (label, style)) in labels.iter().enumerate() {
            let shot = (2..2 + N_SHOT_BUTTONS).contains(&i);
            let r = if shot {
                let w = (260.0 - 10.0 * (N_SHOT_BUTTONS as f32 - 1.0)) / N_SHOT_BUTTONS as f32;
                Rect::new(110.0 + (i - 2) as f32 * (w + 10.0), top + 2.0 * step, w, bh)
            } else {
                let row = if i < 2 { i } else { i + 1 - N_SHOT_BUTTONS };
                Rect::new(110.0, top + row as f32 * step, 260.0, bh)
            };
            let tapped = if shot {
                widgets::icon_button(
                    cx,
                    r,
                    Some(shot_buttons[i - 2].1),
                    Some(label),
                    16.0,
                    *style,
                    i == go.focus,
                )
            } else if i == 0 {
                widgets::button_with_key(cx, r, label, "R", *style, i == go.focus)
            } else {
                widgets::button(cx, r, label, *style, i == go.focus)
            };
            if tapped {
                choice = Some(i);
            }
        }
        // Owner request: after-death chat scrolls over the result panel. It takes no
        // input, so the buttons underneath stay tappable.
        if !self.hides_overlays() {
            self.game.draw_chat(&cx.fonts);
        }
        let Some(c) = choice else {
            return Nav::Stay;
        };
        cx.sfx(Sfx::UiConfirm);
        cx.input.pointer.consume();
        match c {
            0 => {
                self.game.clear_chat();
                Nav::To(Dest::NewRun(RunIntro::Short))
            }
            1 => Nav::To(Dest::Gacha),
            c if (2..2 + N_SHOT_BUTTONS).contains(&c) => {
                // Captured by the app after the full frame is drawn. Index 2 is SAVE
                // (SHARE on Android), 3 is COPY.
                let kind = if c == 2 {
                    crate::shot::ShotKind::Save
                } else {
                    crate::shot::ShotKind::Copy
                };
                self.shot_requested = Some(crate::shot::ShotRequest { height_m, kind });
                self.shot_delay = 1;
                Nav::Stay
            }
            _ => Nav::To(Dest::MainMenu),
        }
    }
}

/// Web reports touches in physical px while `mouse_position()` and
/// `screen_width()` are CSS px; convert so both paths share one space.
fn touch_point(t: &mq::Touch) -> Vec2 {
    #[cfg(target_arch = "wasm32")]
    {
        t.position / macroquad::miniquad::window::dpi_scale()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        t.position
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;
    use crate::save::SaveData;

    fn bgms(ids: &[&'static str]) -> Vec<&'static BgmDef> {
        ids.iter()
            .map(|id| content::bgm(id).expect("built-in bgm"))
            .collect()
    }

    #[test]
    fn shuffle_off_plays_the_equipped_track() {
        let save = SaveData {
            bgm_shuffle: false,
            ..SaveData::default()
        };
        let list = bgms(&["sketchbook_debut", "heartbreak_5050"]);
        assert_eq!(shuffled_bgm(&save, &list, &mut Rng::new(1)), None);
    }

    #[test]
    fn shuffle_picks_only_owned_and_included_tracks() {
        let mut save = SaveData {
            bgm_shuffle: true,
            ..SaveData::default()
        };
        save.unlock("heartbreak_5050");
        save.unlock("schale_coffee_break");
        save.set_in_shuffle("schale_coffee_break", false);
        let list = bgms(&[
            "sketchbook_debut",
            "heartbreak_5050",
            "schale_coffee_break",
            "hollow_cassette", // never unlocked, even when explicitly included
        ]);
        assert!(!save.set_in_shuffle("hollow_cassette", true), "unowned");
        let mut rng = Rng::new(7);
        for _ in 0..50 {
            let id = shuffled_bgm(&save, &list, &mut rng).expect("pool is not empty");
            assert!(id == "sketchbook_debut" || id == "heartbreak_5050", "{id}");
        }
    }

    #[test]
    fn empty_pool_falls_back_to_the_equipped_track() {
        let mut save = SaveData {
            bgm_shuffle: true,
            ..SaveData::default()
        };
        let list = bgms(&["sketchbook_debut"]);
        save.set_in_shuffle("sketchbook_debut", false);
        assert_eq!(shuffled_bgm(&save, &list, &mut Rng::new(3)), None);
    }

    #[test]
    fn pool_returns_every_owned_and_included_track() {
        let mut save = SaveData {
            bgm_shuffle: true,
            ..SaveData::default()
        };
        save.unlock("heartbreak_5050");
        let pool = shuffle_pool(&save, &bgms(&["sketchbook_debut", "heartbreak_5050"]));
        assert_eq!(pool, vec!["sketchbook_debut", "heartbreak_5050"]);
    }
}
