//! Gameplay screen: wraps `GameState`, maps keyboard/mouse/touch to `GameInput`, runs the
//! fixed steps the app hands it, the pause overlay and game over
//! (DESIGN §5.2, §13). Runs pay out via `economy::finish_run` and are saved immediately.

pub mod touch;

use macroquad::input::{self as mq, KeyCode, MouseButton, TouchPhase};
use macroquad::math::{Rect, Vec2};

use super::nav::wrap;
use super::widgets::{self, Style};
use super::{Ctx, Dest, Nav, fmt_thousands};
use crate::audio::Sfx;
use crate::content::{self, Perk, copy};
use crate::economy::{self, RunReward, RunStats};
use crate::game::danmaku::{ChatMemory, Pool};
use crate::game::platforms::{Platform, PlatformKind};
use crate::game::{GameEvent, GameInput, GameState};
use crate::render::{self, Align, palette as pal, v2};
use touch::{FingerEvent, Phase, TouchControls};

enum State {
    Running,
    Paused { focus: usize },
    Over(Box<GameOver>),
}

struct GameOver {
    reward: RunReward,
    stats: RunStats,
    viewers: u32,
    quip: &'static str,
    focus: usize,
}

pub struct Play {
    game: GameState,
    state: State,
    touch: TouchControls,
    steer: f32,
    drag_x: Option<f32>,
    mouse_was_down: bool,
}

/// Pick the run BGM: a random unlocked track when shuffle is on, else the equipped one.
fn start_run_bgm(cx: &mut Ctx) {
    if cx.save.bgm_shuffle {
        let owned: Vec<&str> = content::BGMS
            .iter()
            .filter(|b| cx.save.is_unlocked(b.id))
            .map(|b| b.id)
            .collect();
        if !owned.is_empty() {
            let id = *cx.rng.pick(&owned);
            cx.audio.play_bgm(id);
            return;
        }
    }
    cx.play_menu_bgm();
}

impl Play {
    pub fn new(cx: &mut Ctx) -> Play {
        let seed = (u64::from(cx.rng.next_u32()) << 32) | u64::from(cx.rng.next_u32());
        let mut game = GameState::new(cx.loadout(), seed);
        game.set_best_m(cx.save.best_height_m);
        game.set_chat(
            cx.save.show_chat_toasts,
            std::mem::take(&mut cx.chat_memory),
        );
        start_run_bgm(cx);
        Play {
            game,
            state: State::Running,
            touch: TouchControls::default(),
            steer: 0.0,
            drag_x: None,
            mouse_was_down: false,
        }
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
        }
    }

    /// Hand the session's recently used chat lines back before the run is dropped.
    pub fn take_chat_memory(&mut self) -> ChatMemory {
        self.game.take_chat_memory()
    }

    /// Debug capture (`--shot-screen play --skin <id>`): replace the generated field with a
    /// fixed row of normal, glass decoy and Ghost Ping pads at one height, the camera pinned
    /// at the floor, so the looks can be compared at real in-game scale.
    pub fn shot_glass_row(&mut self) {
        self.state = State::Running;
        let g = &mut self.game;
        g.platforms.clear();
        g.pickups.clear();
        g.enemies.clear();
        g.cam_top = 0.0;
        let row = [
            PlatformKind::Normal,
            PlatformKind::Normal,
            PlatformKind::Breakable,
            PlatformKind::Ghost,
        ];
        for (i, kind) in row.into_iter().enumerate() {
            g.platforms
                .push(Platform::new(kind, 87.0 + 102.0 * i as f32, 520.0));
        }
        g.platforms
            .push(Platform::new(PlatformKind::Normal, 240.0, 740.0));
        g.player.pos = Vec2::new(240.0, 740.0);
        g.player.vel = Vec2::ZERO;
    }

    /// Debug capture: fill the danmaku band so screenshots show the chat.
    pub fn shot_chat(&mut self) {
        for pool in [Pool::M1000, Pool::NewPb, Pool::M500] {
            self.game.chat_burst(pool);
        }
    }

    /// Debug capture (`--shot-screen game_over[_pb]`): end the run at `m` meters, with a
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

    /// Debug capture (`--shot-screen`): run `steps` input-free fixed steps, then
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
                let pos = render::screen_to_logical(t.position);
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
        if steer != 0.0 {
            self.steer = steer;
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
                GameEvent::Shake(amp, secs) => cx.shake.trigger(amp, secs),
                GameEvent::MoneyGained(_) | GameEvent::Died => {}
            }
        }
    }

    fn finish(&mut self, cx: &mut Ctx) {
        let stats = self.game.stats();
        let perk =
            content::character(self.game.loadout.character).map_or(Perk::ComfyVibes, |c| c.perk);
        // No milestone toasts here: the game over panel lists them, and toasts would
        // stack over its buttons.
        let reward = economy::finish_run(&mut cx.save, &stats, perk);
        cx.persist();
        let quip = *cx.rng.pick(copy::GAME_OVER_QUIPS);
        self.state = State::Over(Box::new(GameOver {
            reward,
            stats,
            viewers: self.game.peak_viewers(),
            quip,
            focus: 0,
        }));
        self.touch.clear();
        cx.input.pointer.consume();
    }
}

fn overlay_button(i: usize, top: f32) -> Rect {
    Rect::new(110.0, top + i as f32 * 64.0, 260.0, 52.0)
}

/// Truncate `s` with `...` so it fits `max_w` at `size` in `font`.
fn fit_text(font: &macroquad::text::Font, s: &str, size: f32, max_w: f32) -> String {
    if render::text_width(font, s, size) <= max_w {
        return s.to_owned();
    }
    let mut out = String::new();
    for ch in s.chars() {
        let candidate = format!("{out}{ch}...");
        if render::text_width(font, &candidate, size) > max_w {
            break;
        }
        out.push(ch);
    }
    format!("{out}...")
}

/// Owner request: the playing OST's name stays in the bottom-left corner of the
/// play screen at all times, next to a drawn music note icon (DESIGN §13.4).
fn draw_ost_badge(cx: &Ctx) {
    let id = cx
        .audio
        .current_bgm()
        .map(str::to_owned)
        .unwrap_or_else(|| cx.save.equipped_bgm.clone());
    let title = content::tracks::display_title(&id);
    if title.is_empty() {
        return;
    }
    let size = 11.0;
    let text = fit_text(&cx.fonts.bold, title, size, 220.0);
    let tw = render::text_width(&cx.fonts.bold, &text, size);
    let r = Rect::new(12.0, 772.0, 36.0 + tw, 26.0);
    render::pill(r, pal::with_alpha(pal::PAPER, 0.85), Some((pal::INK, 1.5)));
    render::icons::music_note(v2(r.x + 15.0, r.y + r.h / 2.0), 14.0, pal::INK);
    render::text_in_rect(
        &cx.fonts.bold,
        &text,
        size,
        Rect::new(r.x + 28.0, r.y, tw, r.h),
        pal::INK,
    );
}

impl Play {
    /// One rendered frame; `steps` fixed 1/60 s updates were accumulated by the app.
    pub fn frame(&mut self, cx: &mut Ctx, steps: u32) -> Nav {
        self.game.set_chat_enabled(cx.save.show_chat_toasts);
        if self.is_running() {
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
        self.game.draw(&cx.fonts, cx.touch_hud_visible());
        draw_ost_badge(cx);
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
        let card = Rect::new(70.0, 210.0, 340.0, 380.0);
        render::panel(card);
        widgets::header(cx, copy::PAUSE_TITLE, 236.0);
        let h = format!("{}m", fmt_thousands(self.game.height_m()));
        super::caption(&cx.fonts, &h, 240.0, 270.0);
        let cur = *focus;
        for (i, label) in copy::PAUSE_ITEMS.iter().enumerate() {
            let style = if i == 0 {
                Style::Primary
            } else {
                Style::Normal
            };
            if widgets::button(cx, overlay_button(i, 310.0), label, style, i == cur) {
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
            1 => Nav::To(Dest::NewRun),
            2 => Nav::To(Dest::Settings { from_pause: true }),
            _ => Nav::To(Dest::MainMenu),
        }
    }

    fn over_frame(&mut self, cx: &mut Ctx) -> Nav {
        let State::Over(go) = &mut self.state else {
            return Nav::Stay;
        };
        let keys = cx.input.keys;
        if keys.up || keys.down {
            go.focus = wrap(go.focus, 3, if keys.up { -1 } else { 1 });
            cx.sfx(Sfx::UiMove);
        }
        let mut choice = if keys.confirm() { Some(go.focus) } else { None };
        if keys.r {
            choice = Some(0);
        }
        if keys.back {
            choice = Some(2);
        }
        self.game.chat_update_after_death(cx.dt);
        let go = &**go;
        widgets::dim(0.5);
        let card = Rect::new(50.0, 116.0, 380.0, 624.0);
        let border = if go.reward.new_best {
            pal::RARITY_S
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
            v2(240.0, 144.0),
            tc,
            Align::Center,
            None,
        );
        let h = format!("{} m", fmt_thousands(go.stats.height_m));
        render::draw_text(
            &f.bold,
            &h,
            34.0,
            v2(240.0, 186.0),
            pal::INK,
            Align::Center,
            None,
        );
        let viewers = format!("Peak Viewers: {}", fmt_thousands(go.viewers));
        super::caption(&f, &viewers, 240.0, 236.0);

        let pickups = go.stats.superchat_money + go.stats.enemy_money;
        let height_sh = go.reward.money.saturating_sub(pickups);
        let row = |label: &str, value: String, y: f32, c| {
            render::draw_text(&f.bold, label, 16.0, v2(84.0, y), c, Align::Left, None);
            render::draw_text(&f.bold, &value, 16.0, v2(396.0, y), c, Align::Right, None);
        };
        row("Height Money:", format!("+${height_sh}"), 272.0, pal::INK);
        row(
            "Superchats & Pops:",
            format!("+${pickups}"),
            300.0,
            pal::INK,
        );
        render::fill_rect(Rect::new(84.0, 326.0, 312.0, 2.0), pal::CARD_SHADOW);
        row(
            "TOTAL EARNED:",
            format!("+${}", go.reward.money),
            338.0,
            pal::MONEY,
        );
        let mut y = 372.0;
        for a in go.reward.achievements.iter().take(3) {
            let t = format!("MILESTONE: {} +${}", a.name, a.reward_money);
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
            y += 18.0;
        }
        let quip = format!("\"{}\"", go.quip);
        let mut qy = y.max(380.0) + 10.0;
        for line in render::wrap_text(&f.regular, &quip, 13.0, 300.0)
            .iter()
            .take(3)
        {
            super::caption(&f, line, 240.0, qy);
            qy += 18.0;
        }

        let money = cx.save.money;
        let pull_style = if money >= economy::SINGLE_PULL_PRICE {
            Style::Gold
        } else {
            Style::Normal
        };
        let labels = [
            ("RUN IT BACK (R)".to_string(), Style::Primary),
            (format!("PULL GACHA ({})", fmt_thousands(money)), pull_style),
            ("MAIN MENU".to_string(), Style::Normal),
        ];
        for (i, (label, style)) in labels.iter().enumerate() {
            if widgets::button(cx, overlay_button(i, 520.0), label, *style, i == go.focus) {
                choice = Some(i);
            }
        }
        // Owner request: after-death chat scrolls over the result panel. It takes no
        // input, so the buttons underneath stay tappable.
        self.game.draw_chat(&cx.fonts);
        let Some(c) = choice else {
            return Nav::Stay;
        };
        cx.sfx(Sfx::UiConfirm);
        cx.input.pointer.consume();
        match c {
            0 => {
                self.game.clear_chat();
                Nav::To(Dest::NewRun)
            }
            1 => Nav::To(Dest::Gacha),
            _ => Nav::To(Dest::MainMenu),
        }
    }
}
