//! Run intro (owner request): a playful countdown in a camera viewfinder (3, 2, 1, each
//! with a colored sweep) over a pause button, which then morphs into play; the character
//! fades in mid-screen and drops onto the start pad while "we are LIVE!" shows in big
//! see-through letters over everything, fading out once the run is under way. RUN IT
//! BACK and the pause menu's restart play a short cut from "1" that says "we are BACK".
//! A tap or key skips to the entrance.

use macroquad::color::Color;
use macroquad::math::{Rect, Vec2};

use crate::render::palette::{self as pal, rgb};
use crate::render::{self, Fonts, Mesh, v2};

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
    /// Countdown digits, one per `slot` seconds from 0, over the pause button.
    digits: &'static [u8],
    slot: f32,
    /// After the countdown the pause button turns into play over `morph_len`.
    morph_len: f32,
    /// The character and the words appear, and the BGM starts.
    enter_at: f32,
    /// The character lands on the pad and the run starts.
    land_at: f32,
    words: &'static str,
}

impl Timeline {
    fn count_end(&self) -> f32 {
        self.digits.len() as f32 * self.slot
    }
}

const FULL: Timeline = Timeline {
    digits: &[3, 2, 1],
    slot: 0.6,
    morph_len: 0.5,
    enter_at: 2.3,
    land_at: 3.0,
    words: "LIVE!",
};

const SHORT: Timeline = Timeline {
    digits: &[1],
    slot: 0.35,
    morph_len: 0.25,
    enter_at: 0.6,
    land_at: 1.0,
    words: "BACK",
};

/// The words fade out over this long once the run has started.
const WORDS_FADE_S: f32 = 1.5;
/// Share of the drop over which the character fades in.
const FADE_IN_SHARE: f32 = 0.45;
/// Screen y the character's feet start the drop from.
pub const ENTER_Y: f32 = render::LOGICAL_H / 2.0;
/// Center of the countdown viewfinder, and of the pause/play button under it.
const VIEWFINDER: Vec2 = Vec2::new(240.0, 300.0 + render::EXTRA_H / 2.0);
const BUTTON: Vec2 = Vec2::new(240.0, 520.0 + render::EXTRA_H / 2.0);
/// Alpha of the big foreground letters (the combo display's see-through look).
const LETTER_ALPHA: f32 = 0.55;
/// Raster sizes of the display text; pops zoom around them.
const DIGIT_SIZE: f32 = 170.0;
const SMALL_WORD_SIZE: f32 = 44.0;
const BIG_WORD_SIZE: f32 = 118.0;

/// Rasterize the intro's display glyphs ahead of time (see `danmaku::warm_glyphs`).
pub fn warm_glyphs(fonts: &Fonts) {
    render::warm_text(&fonts.bold, "321", DIGIT_SIZE);
    render::warm_text(&fonts.bold, "we are", SMALL_WORD_SIZE);
    render::warm_text(&fonts.bold, "LIVE!BACK", BIG_WORD_SIZE);
}

/// Moments the play screen reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// A countdown digit appears.
    Tick(u8),
    /// The pause button turns into play.
    Play,
    /// The character and "we are LIVE!" (or BACK) appear: start the BGM.
    Live,
    /// The character landed: the run starts.
    Land,
}

pub struct Intro {
    line: &'static Timeline,
    t: f32,
    /// How far above its spot the character starts dropping.
    drop: f32,
}

impl Intro {
    /// `drop`: how far above its spot (on the start pad) the character appears.
    pub fn new(kind: RunIntro, drop: f32) -> Option<Intro> {
        let line = match kind {
            RunIntro::Full => &FULL,
            RunIntro::Short => &SHORT,
            RunIntro::None => return None,
        };
        Some(Intro {
            line,
            t: 0.0,
            drop: drop.max(0.0),
        })
    }

    /// True until the character has landed.
    pub fn holds_the_run(&self) -> bool {
        self.t < self.line.land_at
    }

    /// True while anything is still drawn (the words fade after the landing).
    pub fn visible(&self) -> bool {
        self.t < self.line.land_at + WORDS_FADE_S
    }

    /// Jump straight to the entrance.
    pub fn skip(&mut self) -> Vec<Cue> {
        if self.t >= self.line.enter_at {
            return Vec::new();
        }
        // Just past the entrance, so the next `advance` does not cross it again.
        self.t = self.line.enter_at + 1e-4;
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
        if crossed(l.count_end() + l.morph_len * 0.5) {
            out.push(Cue::Play);
        }
        if crossed(l.enter_at) {
            out.push(Cue::Live);
        }
        if crossed(l.land_at) {
            out.push(Cue::Land);
        }
        out
    }

    fn entrance(&self) -> f32 {
        let l = self.line;
        ((self.t - l.enter_at) / (l.land_at - l.enter_at)).clamp(0.0, 1.0)
    }

    /// How far above its spot to draw the character, falling faster and faster.
    pub fn player_offset(&self) -> f32 {
        let k = self.entrance();
        self.drop * (1.0 - k * k)
    }

    /// The character's opacity: hidden until the entrance, then fading in.
    pub fn player_alpha(&self) -> f32 {
        if self.t < self.line.enter_at {
            return 0.0;
        }
        (self.entrance() / FADE_IN_SHARE).min(1.0)
    }

    pub fn draw(&self, fonts: &Fonts) {
        let l = self.line;
        let t = self.t;
        let count_end = l.count_end();
        // A light paper wash keeps the stage visible but quiet until the entrance.
        let wash = 0.35 * (1.0 - (t - l.enter_at) / 0.3).clamp(0.0, 1.0);
        if wash > 0.0 {
            render::fill_rect(
                Rect::new(0.0, 0.0, render::LOGICAL_W, render::LOGICAL_H),
                pal::with_alpha(pal::PAPER, wash),
            );
        }
        if t < count_end {
            let i = ((t / l.slot) as usize).min(l.digits.len() - 1);
            let p = (t - i as f32 * l.slot) / l.slot;
            draw_countdown(fonts, l.digits[i], p);
        }
        // The button pops in with the countdown, turns into play after it, and pops
        // away as the character enters.
        let pop_in = ease_out(t * 5.0);
        let pop_out = 1.0 - ((t - l.enter_at) / 0.25).clamp(0.0, 1.0);
        let size = pop_in * pop_out;
        if size > 0.0 {
            let morph = ((t - count_end) / l.morph_len).clamp(0.0, 1.0);
            draw_play_button(morph, size);
        }
        if t >= l.enter_at {
            let since = t - l.enter_at;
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
    let c = VIEWFINDER;
    let col = digit_color(digit);
    let pop = ease_out(p * 4.0);
    let mut m = Mesh::new();
    let (half, arm, w) = (138.0, 40.0, 7.0);
    let ink = pal::with_alpha(pal::INK, 0.55);
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = c + v2(sx * half, sy * half);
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
    let r = 106.0 * (0.85 + 0.15 * pop);
    m.disc(c, r + 6.0, pal::with_alpha(pal::WHITE, 0.55));
    m.disc(c, r, pal::with_alpha(col, 0.22));
    // Sweep: a pie slice growing clockwise from 12 o'clock.
    let sweep = p.clamp(0.0, 1.0) * std::f32::consts::TAU;
    let steps = 48;
    for s in 0..steps {
        let a0 = sweep * s as f32 / steps as f32;
        let a1 = sweep * (s + 1) as f32 / steps as f32;
        m.tri(
            c,
            around(c, r, a0),
            around(c, r, a1),
            pal::with_alpha(col, 0.45),
        );
    }
    let ring: Vec<Vec2> = (0..64)
        .map(|i| around(c, r, i as f32 / 64.0 * std::f32::consts::TAU))
        .collect();
    m.stroke(&ring, 4.0, pal::with_alpha(pal::WHITE, 0.9), true);
    // Dashed inner ring and four ticks instead of a crosshair.
    for i in (0..24).step_by(2) {
        let a0 = i as f32 / 24.0 * std::f32::consts::TAU;
        let a1 = (i + 1) as f32 / 24.0 * std::f32::consts::TAU;
        m.stroke(
            &[around(c, r * 0.8, a0), around(c, r * 0.8, a1)],
            2.5,
            pal::with_alpha(pal::WHITE, 0.8),
            false,
        );
    }
    for q in 0..4 {
        let a = q as f32 * std::f32::consts::FRAC_PI_2;
        m.stroke(
            &[around(c, r + 10.0, a), around(c, r + 26.0, a)],
            4.0,
            ink,
            false,
        );
    }
    m.draw();
    let tint = pal::lerp(col, pal::INK, 0.55);
    render::draw_display(
        &fonts.bold,
        &digit.to_string(),
        DIGIT_SIZE,
        1.25 - 0.25 * pop,
        c,
        pal::with_alpha(tint, LETTER_ALPHA),
        0.0,
    );
}

/// A round pink button, `size` 0..1 of its full size, whose pause bars fold into a play
/// triangle as `k` goes 0..1.
fn draw_play_button(k: f32, size: f32) {
    let morph = k * k * (3.0 - 2.0 * k);
    let grow = 1.0 + 0.15 * (k * std::f32::consts::PI).sin();
    let r = 46.0 * size * grow;
    let c = BUTTON;
    let mut m = Mesh::new();
    m.disc(c + v2(3.0, 5.0), r, pal::with_alpha(pal::INK, 0.25));
    m.disc(c, r, pal::MONEY);
    let ring: Vec<Vec2> = (0..48)
        .map(|i| around(c, r, i as f32 / 48.0 * std::f32::consts::TAU))
        .collect();
    m.stroke(&ring, 3.0, pal::INK, true);
    for quad in pause_to_play(r * 0.42, morph) {
        let pts: Vec<Vec2> = quad.iter().map(|q| c + *q).collect();
        m.poly(&pts, pal::WHITE);
    }
    m.draw();
}

/// The two pause bars as quads, interpolated toward the two halves of a play triangle
/// (`k` 0 = pause, 1 = play); `h` is the half height.
fn pause_to_play(h: f32, k: f32) -> [[Vec2; 4]; 2] {
    let (bar, gap) = (h * 0.42, h * 0.28);
    let left_x = -h * 0.75;
    let tip = h;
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
    let zoom = 1.35 - 0.35 * pop;
    let a = LETTER_ALPHA * pop * fade;
    let small_h = SMALL_WORD_SIZE * zoom * 0.73;
    let big_h = BIG_WORD_SIZE * zoom * 0.73;
    let top = 300.0 + render::EXTRA_H / 2.0;
    render::draw_display(
        &fonts.bold,
        "we are",
        SMALL_WORD_SIZE,
        zoom,
        v2(240.0, top + small_h / 2.0),
        pal::with_alpha(pal::INK, a),
        0.0,
    );
    let hue = if word.starts_with("LIVE") {
        pal::DANGER
    } else {
        rgb(0x0EA5E9)
    };
    render::draw_display(
        &fonts.bold,
        word,
        BIG_WORD_SIZE,
        zoom,
        v2(240.0, top + small_h * 1.6 + big_h / 2.0),
        pal::with_alpha(hue, a),
        -4.0,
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
        let mut intro = Intro::new(RunIntro::Full, 300.0).unwrap();
        let cues = run(&mut intro, 3.0 + WORDS_FADE_S + 0.1);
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
        let mut intro = Intro::new(RunIntro::Short, 300.0).unwrap();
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
        let mut intro = Intro::new(RunIntro::Full, 300.0).unwrap();
        intro.advance(0.5);
        assert_eq!(intro.skip(), [Cue::Live]);
        assert!(intro.skip().is_empty(), "a second skip does nothing");
        assert!(
            (intro.player_offset() - 300.0).abs() < 0.01,
            "the drop starts mid-screen"
        );
        assert!(intro.player_alpha() < 0.01, "and fades in from nothing");
        let cues = run(&mut intro, 1.0);
        assert!(cues.iter().any(|c| c.1 == Cue::Land));
        assert!(!cues.iter().any(|c| c.1 == Cue::Live));
        assert_eq!(intro.player_offset(), 0.0);
        assert_eq!(intro.player_alpha(), 1.0);
    }

    #[test]
    fn no_intro_for_debug_runs() {
        assert!(Intro::new(RunIntro::None, 300.0).is_none());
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
