//! Run intro (owner request): a playful countdown in a camera viewfinder (3, 2, 1, each
//! with a colored sweep), a pause button that morphs into play, "we are LIVE!" in big
//! see-through letters over everything, then the character drops onto the start pad and
//! the run begins. RUN IT BACK and the pause menu's restart play a short cut from "1"
//! that says "we are BACK". A tap or key skips to the drop.

use macroquad::color::Color;
use macroquad::math::Vec2;

use crate::render::palette::{self as pal, rgb};
use crate::render::{self, Align, Fonts, Mesh, v2};

/// Which intro a new run plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunIntro {
    /// PLAY from the main menu: 3, 2, 1, "we are LIVE!" (3 s).
    Full,
    /// RUN IT BACK / restart: 1, "we are BACK" (1 s).
    Short,
    /// Start at once (`--event` debug runs, screenshots).
    None,
}

/// What happens when, in seconds from the start of the intro.
struct Timeline {
    /// Countdown digits, one per `slot` seconds from 0.
    digits: &'static [u8],
    slot: f32,
    /// The pause button pops in here and turns into play over `icon_len`.
    icon_at: f32,
    icon_len: f32,
    /// The words appear and the BGM starts.
    words_at: f32,
    /// The character starts dropping; it lands, and the run starts, at `land_at`.
    drop_at: f32,
    land_at: f32,
    words: &'static str,
}

const FULL: Timeline = Timeline {
    digits: &[3, 2, 1],
    slot: 0.6,
    icon_at: 1.8,
    icon_len: 0.5,
    words_at: 2.3,
    drop_at: 2.55,
    land_at: 3.0,
    words: "LIVE!",
};

const SHORT: Timeline = Timeline {
    digits: &[1],
    slot: 0.35,
    icon_at: 0.35,
    icon_len: 0.25,
    words_at: 0.6,
    drop_at: 0.62,
    land_at: 1.0,
    words: "BACK",
};

/// The words fade out over this long once the run has started.
const WORDS_FADE_S: f32 = 0.6;
/// How far above its spot the character starts its drop.
const DROP_HEIGHT: f32 = 820.0;
/// Center of the countdown viewfinder.
const CENTER: Vec2 = Vec2::new(240.0, 360.0);
/// Alpha of the big foreground letters (the combo display's see-through look).
const LETTER_ALPHA: f32 = 0.55;

/// Moments the play screen reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// A countdown digit appears.
    Tick(u8),
    /// The pause button turns into play.
    Play,
    /// "we are LIVE!" (or BACK): start the BGM.
    Live,
    /// The character landed: the run starts.
    Land,
}

pub struct Intro {
    line: &'static Timeline,
    t: f32,
}

impl Intro {
    pub fn new(kind: RunIntro) -> Option<Intro> {
        let line = match kind {
            RunIntro::Full => &FULL,
            RunIntro::Short => &SHORT,
            RunIntro::None => return None,
        };
        Some(Intro { line, t: 0.0 })
    }

    /// True until the character has landed.
    pub fn holds_the_run(&self) -> bool {
        self.t < self.line.land_at
    }

    /// True while anything is still drawn (the words fade after the landing).
    pub fn visible(&self) -> bool {
        self.t < self.line.land_at + WORDS_FADE_S
    }

    /// Jump straight to the words and the drop.
    pub fn skip(&mut self) -> Vec<Cue> {
        if self.t >= self.line.words_at {
            return Vec::new();
        }
        // Just past the words, so the next `advance` does not cross them again.
        self.t = self.line.words_at + 1e-4;
        vec![Cue::Live]
    }

    /// Advance by `dt`, returning the cues crossed on the way.
    pub fn advance(&mut self, dt: f32) -> Vec<Cue> {
        let (a, b) = (self.t, self.t + dt);
        self.t = b;
        let l = self.line;
        let crossed = |at: f32| a <= at && at < b;
        let mut out = Vec::new();
        for (i, &d) in l.digits.iter().enumerate() {
            if crossed(i as f32 * l.slot) {
                out.push(Cue::Tick(d));
            }
        }
        if crossed(l.icon_at + l.icon_len * 0.5) {
            out.push(Cue::Play);
        }
        if crossed(l.words_at) {
            out.push(Cue::Live);
        }
        if crossed(l.land_at) {
            out.push(Cue::Land);
        }
        out
    }

    /// How far above its spot to draw the character: off-screen until the drop, then
    /// falling faster and faster onto the pad.
    pub fn player_offset(&self) -> f32 {
        let l = self.line;
        if self.t < l.drop_at {
            return DROP_HEIGHT * 2.0;
        }
        let k = ((self.t - l.drop_at) / (l.land_at - l.drop_at)).clamp(0.0, 1.0);
        DROP_HEIGHT * (1.0 - k * k)
    }

    pub fn draw(&self, fonts: &Fonts) {
        let l = self.line;
        let t = self.t;
        let count_end = l.digits.len() as f32 * l.slot;
        // A light paper wash keeps the stage visible but quiet until the words.
        let wash = if t < l.words_at {
            0.35
        } else {
            0.35 * (1.0 - (t - l.words_at) / 0.3).clamp(0.0, 1.0)
        };
        if wash > 0.0 {
            render::fill_rect(
                macroquad::math::Rect::new(0.0, 0.0, render::LOGICAL_W, render::LOGICAL_H),
                pal::with_alpha(pal::PAPER, wash),
            );
        }
        if t < count_end {
            let i = ((t / l.slot) as usize).min(l.digits.len() - 1);
            let p = (t - i as f32 * l.slot) / l.slot;
            draw_countdown(fonts, l.digits[i], p);
        } else if t < l.words_at {
            draw_play_button((t - l.icon_at) / l.icon_len);
        }
        if t >= l.words_at {
            let since = t - l.words_at;
            let fade = (1.0 - (t - l.land_at) / WORDS_FADE_S).clamp(0.0, 1.0);
            draw_words(fonts, l.words, since, fade);
        }
    }
}

/// Sweep color per digit: mint, sky, pink.
fn digit_color(d: u8) -> Color {
    match d {
        3 => pal::MINT,
        2 => pal::SKY,
        _ => pal::MONEY,
    }
}

fn ease_out(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    1.0 - (1.0 - k) * (1.0 - k)
}

/// Point on a circle; 0 rad is up, growing clockwise.
fn around(c: Vec2, r: f32, a: f32) -> Vec2 {
    v2(c.x + r * a.sin(), c.y - r * a.cos())
}

/// A camera viewfinder (corner brackets, tick marks), a disc with a clockwise sweep that
/// fills over the digit's slot `p`, and the digit itself popping in.
fn draw_countdown(fonts: &Fonts, digit: u8, p: f32) {
    let col = digit_color(digit);
    let pop = ease_out(p * 4.0);
    let mut m = Mesh::new();
    // Corner brackets of a rounded viewfinder.
    let (half, arm, w) = (150.0, 42.0, 7.0);
    let ink = pal::with_alpha(pal::INK, 0.55);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = CENTER + v2(sx * half, sy * half);
        m.stroke(
            &[
                corner - v2(0.0, sy * arm),
                corner,
                corner - v2(sx * arm, 0.0),
            ],
            w,
            ink,
            false,
        );
    }
    let r = 118.0 * (0.85 + 0.15 * pop);
    m.disc(CENTER, r + 6.0, pal::with_alpha(pal::WHITE, 0.55));
    m.disc(CENTER, r, pal::with_alpha(col, 0.22));
    // Sweep: a pie slice growing clockwise from 12 o'clock.
    let sweep = p.clamp(0.0, 1.0) * std::f32::consts::TAU;
    let steps = 48;
    for s in 0..steps {
        let a0 = sweep * s as f32 / steps as f32;
        let a1 = sweep * (s + 1) as f32 / steps as f32;
        m.tri(
            CENTER,
            around(CENTER, r, a0),
            around(CENTER, r, a1),
            pal::with_alpha(col, 0.45),
        );
    }
    let ring: Vec<Vec2> = (0..64)
        .map(|i| around(CENTER, r, i as f32 / 64.0 * std::f32::consts::TAU))
        .collect();
    m.stroke(&ring, 4.0, pal::with_alpha(pal::WHITE, 0.9), true);
    // Dashed inner ring and four ticks instead of a crosshair.
    for i in 0..24 {
        if i % 2 == 0 {
            let a0 = i as f32 / 24.0 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / 24.0 * std::f32::consts::TAU;
            m.stroke(
                &[around(CENTER, r * 0.8, a0), around(CENTER, r * 0.8, a1)],
                2.5,
                pal::with_alpha(pal::WHITE, 0.8),
                false,
            );
        }
    }
    for q in 0..4 {
        let a = q as f32 * std::f32::consts::FRAC_PI_2;
        m.stroke(
            &[around(CENTER, r + 10.0, a), around(CENTER, r + 26.0, a)],
            4.0,
            ink,
            false,
        );
    }
    m.draw();
    let size = 190.0 * (1.25 - 0.25 * pop);
    let tint = pal::lerp(col, pal::INK, 0.55);
    render::draw_text(
        &fonts.bold,
        &digit.to_string(),
        size,
        v2(CENTER.x, CENTER.y - size * 0.73 / 2.0),
        pal::with_alpha(tint, LETTER_ALPHA),
        Align::Center,
        None,
    );
}

/// A round pink button whose pause bars fold into a play triangle as `k` goes 0..1.
fn draw_play_button(k: f32) {
    let pop = ease_out(k * 3.0);
    let morph = ((k - 0.35) / 0.4).clamp(0.0, 1.0);
    let morph = morph * morph * (3.0 - 2.0 * morph);
    let r = 64.0 * (0.6 + 0.4 * pop);
    let mut m = Mesh::new();
    m.disc(CENTER + v2(3.0, 5.0), r, pal::with_alpha(pal::INK, 0.25));
    m.disc(CENTER, r, pal::MONEY);
    let ring: Vec<Vec2> = (0..48)
        .map(|i| around(CENTER, r, i as f32 / 48.0 * std::f32::consts::TAU))
        .collect();
    m.stroke(&ring, 3.0, pal::INK, true);
    let h = r * 0.42;
    for quad in pause_to_play(h, morph) {
        let pts: Vec<Vec2> = quad.iter().map(|q| CENTER + *q).collect();
        m.poly(&pts, pal::WHITE);
    }
    m.draw();
}

/// The two pause bars as quads, interpolated toward the two halves of a play triangle
/// (`k` 0 = pause, 1 = play); `h` is the half height.
fn pause_to_play(h: f32, k: f32) -> [[Vec2; 4]; 2] {
    let (bar, gap) = (h * 0.42, h * 0.28);
    let left_x = -h * 0.75;
    let tip = h * 1.0;
    let mid = (left_x + tip) / 2.0;
    // Half height of the triangle at `x`.
    let half = |x: f32| h * (tip - x) / (tip - left_x);
    let pause = [
        [
            v2(-gap - bar, -h),
            v2(-gap, -h),
            v2(-gap, h),
            v2(-gap - bar, h),
        ],
        [v2(gap, -h), v2(gap + bar, -h), v2(gap + bar, h), v2(gap, h)],
    ];
    let play = [
        [
            v2(left_x, -h),
            v2(mid, -half(mid)),
            v2(mid, half(mid)),
            v2(left_x, h),
        ],
        [
            v2(mid, -half(mid)),
            v2(tip, 0.0),
            v2(tip, 0.0),
            v2(mid, half(mid)),
        ],
    ];
    let mut out = pause;
    for (q, quad) in out.iter_mut().enumerate() {
        for (i, p) in quad.iter_mut().enumerate() {
            *p = p.lerp(play[q][i], k);
        }
    }
    out
}

/// "we are" over the big word, popping in over everything, see-through like the combo.
fn draw_words(fonts: &Fonts, word: &str, since: f32, fade: f32) {
    if fade <= 0.0 {
        return;
    }
    let pop = ease_out(since * 4.0);
    let scale = 1.35 - 0.35 * pop;
    let a = LETTER_ALPHA * pop.min(1.0) * fade;
    let small = 44.0 * scale;
    let big = 118.0 * scale;
    let y = 300.0;
    render::draw_text(
        &fonts.bold,
        "we are",
        small,
        v2(240.0, y),
        pal::with_alpha(pal::INK, a),
        Align::Center,
        None,
    );
    let hue = if word.starts_with("LIVE") {
        pal::DANGER
    } else {
        rgb(0x0EA5E9)
    };
    render::draw_text_rot(
        &fonts.bold,
        word,
        big,
        v2(240.0, y + small * 0.9 + big * 0.73 / 2.0),
        pal::with_alpha(hue, a),
        -4.0,
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(intro: &mut Intro, secs: f32) -> Vec<(f32, Cue)> {
        let dt = 1.0 / 60.0;
        let mut out = Vec::new();
        let mut t = 0.0;
        while t < secs {
            for c in intro.advance(dt) {
                out.push((t, c));
            }
            t += dt;
        }
        out
    }

    #[test]
    fn the_full_intro_counts_down_then_goes_live_and_lands_at_three_seconds() {
        let mut intro = Intro::new(RunIntro::Full).unwrap();
        let cues = run(&mut intro, 4.0);
        let kinds: Vec<Cue> = cues.iter().map(|c| c.1).collect();
        assert_eq!(
            kinds,
            [
                Cue::Tick(3),
                Cue::Tick(2),
                Cue::Tick(1),
                Cue::Play,
                Cue::Live,
                Cue::Land
            ]
        );
        let land = cues.last().unwrap().0;
        assert!((land - 3.0).abs() < 0.05, "{land}");
        assert!(!intro.holds_the_run() && !intro.visible());
    }

    #[test]
    fn the_short_intro_starts_at_one_and_lands_in_about_a_second() {
        let mut intro = Intro::new(RunIntro::Short).unwrap();
        let cues = run(&mut intro, 2.0);
        assert_eq!(cues[0].1, Cue::Tick(1));
        let land = cues.iter().find(|c| c.1 == Cue::Land).unwrap().0;
        assert!((land - 1.0).abs() < 0.05, "{land}");
        assert_eq!(
            cues.iter().filter(|c| matches!(c.1, Cue::Tick(_))).count(),
            1
        );
    }

    #[test]
    fn skipping_goes_live_once_and_still_drops() {
        let mut intro = Intro::new(RunIntro::Full).unwrap();
        intro.advance(0.5);
        assert_eq!(intro.skip(), [Cue::Live]);
        assert!(intro.skip().is_empty(), "a second skip does nothing");
        assert!(intro.player_offset() > DROP_HEIGHT, "not dropping yet");
        let cues = run(&mut intro, 1.0);
        assert!(cues.iter().any(|c| c.1 == Cue::Land));
        assert!(!cues.iter().any(|c| c.1 == Cue::Live));
        assert_eq!(intro.player_offset(), 0.0);
    }

    #[test]
    fn no_intro_for_debug_runs() {
        assert!(Intro::new(RunIntro::None).is_none());
    }

    #[test]
    fn the_icon_morph_ends_as_a_triangle() {
        let [a, b] = pause_to_play(10.0, 1.0);
        assert!(a[1].distance(b[0]) < 1e-4, "the halves meet");
        assert!(b[1].distance(b[2]) < 1e-4, "the tip is a point");
        let [l, r] = pause_to_play(10.0, 0.0);
        assert!(l[1].x < r[0].x, "two separate bars");
    }
}
