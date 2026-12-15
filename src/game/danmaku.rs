//! Niconico-style danmaku chat (DESIGN §7.3): comments scroll right to left through
//! the `y = 68..398` band in non-overlapping lanes. Everything except `draw` is pure
//! simulation so lane allocation, bursts and anti-repetition are unit-testable.
//! `ChatMemory` (recently used lines per pool) outlives a run: the app hands it to each
//! new `GameState` so the same milestone does not replay the same lines.

use std::collections::VecDeque;

use macroquad::color::Color;

use crate::content::copy;
use crate::render::palette::{self as pal, rgb};
use crate::render::{self, Align, Fonts, v2};
use crate::rng::Rng;

pub const BAND_TOP: f32 = 68.0;
pub const BAND_BOTTOM: f32 = 398.0;
pub const LANES: usize = 11;
pub const LANE_H: f32 = 30.0;
const LANE_JITTER: f32 = 3.0;
/// Comments enter here and leave once `x + width < EXIT_X`.
pub const ENTRY_X: f32 = 486.0;
pub const EXIT_X: f32 = -12.0;
/// Horizontal gap kept between comments sharing a lane.
pub const GAP: f32 = 24.0;
pub const MAX_ACTIVE: usize = 14;
const DUR_MIN: f32 = 3.55;
const DUR_MAX: f32 = 4.45;
pub const OUTLINE: f32 = 1.8;
const OUTLINE_INK: Color = rgb(0x181622);
/// Liberation Sans cap height / descent as fractions of the font size.
const CAP: f32 = 0.73;
const DESCENT: f32 = 0.21;
const BURST_GAP_MIN: f32 = 0.14;
const BURST_GAP_MAX: f32 = 0.32;
const DEFER: f32 = 0.25;
const MAX_RETRIES: u8 = 2;
const AMBIENT_MIN_M: u32 = 15;
const AMBIENT_AFTER_BURST: f32 = 3.0;
const STREAK_WINDOW: f32 = 4.0;
const PB_MIN_PRIOR_M: u32 = 100;
const REGULAR_ALPHA: f32 = 158.0 / 255.0;
const REGULAR_OUTLINE_ALPHA: f32 = 0.72;
const PREMIUM_ALPHA: f32 = 190.0 / 255.0;
const PREMIUM_OUTLINE_ALPHA: f32 = 0.82;
const PREMIUM_COLORS: [Color; 5] = [
    rgb(0xFACC15),
    rgb(0x38BDF8),
    rgb(0xF472B6),
    rgb(0xA3E635),
    rgb(0xFB7185),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    Ambient,
    M250,
    M500,
    M1000,
    M1500,
    M2500,
    M3000,
    M5000,
    M7500,
    NewPb,
    SpringStreak,
    PowerUp,
    EnemyPop,
    NearDeath,
}

const POOL_COUNT: usize = 14;

/// Height milestones (meters) in climbing order.
pub const MILESTONES: [(u32, Pool); 8] = [
    (250, Pool::M250),
    (500, Pool::M500),
    (1000, Pool::M1000),
    (1500, Pool::M1500),
    (2500, Pool::M2500),
    (3000, Pool::M3000),
    (5000, Pool::M5000),
    (7500, Pool::M7500),
];

impl Pool {
    pub fn lines(self) -> &'static [&'static str] {
        match self {
            Pool::Ambient => copy::CHAT_AMBIENT,
            Pool::M250 => copy::CHAT_250M,
            Pool::M500 => copy::CHAT_500M,
            Pool::M1000 => copy::CHAT_1000M,
            Pool::M1500 => copy::CHAT_1500M,
            Pool::M2500 => copy::CHAT_2500M,
            Pool::M3000 => copy::CHAT_3000M,
            Pool::M5000 => copy::CHAT_5000M,
            Pool::M7500 => copy::CHAT_7500M,
            Pool::NewPb => copy::CHAT_NEW_PB,
            Pool::SpringStreak => copy::CHAT_SPRING_STREAK,
            Pool::PowerUp => copy::CHAT_POWER_UP,
            Pool::EnemyPop => copy::CHAT_ENEMY_POP,
            Pool::NearDeath => copy::CHAT_NEAR_DEATH,
        }
    }

    /// Comments per burst (trigger table).
    pub fn burst_size(self) -> usize {
        match self {
            Pool::Ambient => 1,
            Pool::M250 | Pool::NearDeath | Pool::PowerUp => 4,
            Pool::M500 | Pool::M1500 => 5,
            Pool::M1000 | Pool::M2500 | Pool::M3000 | Pool::NewPb => 6,
            Pool::M5000 | Pool::M7500 => 8,
            Pool::SpringStreak => 3,
            Pool::EnemyPop => 2,
        }
    }

    fn premium_chance(self) -> f32 {
        match self {
            Pool::NewPb => 0.50,
            Pool::M1000 | Pool::M2500 | Pool::M3000 | Pool::M5000 | Pool::M7500 => 0.35,
            _ => 0.18,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Non-milestone triggers reported by the game (trigger table, DESIGN §7.3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatEvent {
    /// Spring or zipline bounce; two within 4 s make a streak.
    Boost,
    PowerUp,
    EnemyPop,
    /// Pad caught near the bottom of the screen, or a Whale Shield absorbed a hit.
    NearDeath,
}

impl ChatEvent {
    fn slot(self) -> usize {
        self as usize
    }

    fn cooldown(self) -> f32 {
        match self {
            ChatEvent::Boost | ChatEvent::NearDeath => 8.0,
            ChatEvent::PowerUp => 6.0,
            ChatEvent::EnemyPop => 5.0,
        }
    }

    fn pool(self) -> Pool {
        match self {
            ChatEvent::Boost => Pool::SpringStreak,
            ChatEvent::PowerUp => Pool::PowerUp,
            ChatEvent::EnemyPop => Pool::EnemyPop,
            ChatEvent::NearDeath => Pool::NearDeath,
        }
    }
}

/// Per-pool FIFO of recently shown line indices (capacity `len / 2`), kept for the session.
#[derive(Clone, Debug, Default)]
pub struct ChatMemory {
    recent: [VecDeque<usize>; POOL_COUNT],
}

impl ChatMemory {
    fn capacity(pool: Pool) -> usize {
        pool.lines().len() / 2
    }

    pub fn recent(&self, pool: Pool) -> &VecDeque<usize> {
        &self.recent[pool.index()]
    }

    /// `n` distinct line indices, preferring lines not in the ring; falls back to the
    /// oldest remembered lines only when the pool has fewer fresh lines than `n`.
    fn choose(&self, pool: Pool, n: usize, rng: &mut Rng) -> Vec<usize> {
        let ring = self.recent(pool);
        let mut fresh: Vec<usize> = (0..pool.lines().len())
            .filter(|i| !ring.contains(i))
            .collect();
        rng.shuffle(&mut fresh);
        fresh.truncate(n);
        for &i in ring {
            if fresh.len() >= n {
                break;
            }
            fresh.push(i);
        }
        fresh
    }

    fn remember(&mut self, pool: Pool, i: usize) {
        let cap = Self::capacity(pool);
        let ring = &mut self.recent[pool.index()];
        ring.retain(|&j| j != i);
        ring.push_back(i);
        while ring.len() > cap {
            ring.pop_front();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tint {
    Regular,
    Premium(Color),
}

#[derive(Clone, Debug)]
pub struct Comment {
    pub text: &'static str,
    /// Left edge and cap top (logical px, screen space).
    pub x: f32,
    pub y: f32,
    pub lane: usize,
    pub width: f32,
    pub speed: f32,
    pub size: f32,
    pub tint: Tint,
}

impl Comment {
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    /// Vertical extent including descenders and outline.
    pub fn top(&self) -> f32 {
        self.y - OUTLINE
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.size * (CAP + DESCENT) + OUTLINE
    }
}

#[derive(Clone, Debug)]
struct Pending {
    text: &'static str,
    delay: f32,
    retries: u8,
    premium: f32,
}

/// One run's danmaku stream.
pub struct Danmaku {
    enabled: bool,
    memory: ChatMemory,
    comments: Vec<Comment>,
    queue: Vec<Pending>,
    rng: Rng,
    time: f32,
    ambient_t: f32,
    next_milestone: usize,
    pb_done: bool,
    pops: u32,
    last_boost: Option<f32>,
    ready_at: [f32; 4],
    bg_ambient: Vec<&'static str>,
}

impl Danmaku {
    pub fn new(seed: u64) -> Danmaku {
        let mut rng = Rng::new(seed);
        let ambient_t = ambient_interval(0, &mut rng);
        Danmaku {
            enabled: true,
            memory: ChatMemory::default(),
            comments: Vec::new(),
            queue: Vec::new(),
            rng,
            time: 0.0,
            ambient_t,
            next_milestone: 0,
            pb_done: false,
            pops: 0,
            last_boost: None,
            ready_at: [0.0; 4],
            bg_ambient: Vec::new(),
        }
    }

    /// Add the equipped background's two ambient lines to the ambient pool (DESIGN-BACKGROUNDS §6).
    pub fn set_background(&mut self, bg_id: &str) {
        self.bg_ambient = crate::content::copy::background_chat(bg_id).to_vec();
    }

    /// Turning chat off clears everything on screen and in the queue.
    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        if !on {
            self.comments.clear();
            self.queue.clear();
        }
    }

    pub fn set_memory(&mut self, memory: ChatMemory) {
        self.memory = memory;
    }

    pub fn take_memory(&mut self) -> ChatMemory {
        std::mem::take(&mut self.memory)
    }

    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    /// Advance `dt` seconds: scroll, fire height/PB milestones, release queued burst
    /// comments and the ambient trickle. `prior_best_m` is the PB before this run.
    pub fn update(&mut self, dt: f32, height_m: u32, prior_best_m: u32, viewers: u32) {
        self.time += dt;
        for c in &mut self.comments {
            c.x -= c.speed * dt;
        }
        self.comments.retain(|c| c.right() >= EXIT_X);

        while let Some(&(at, pool)) = MILESTONES.get(self.next_milestone) {
            if height_m < at {
                break;
            }
            self.next_milestone += 1;
            self.burst(pool);
        }
        if !self.pb_done && prior_best_m >= PB_MIN_PRIOR_M && height_m > prior_best_m {
            self.pb_done = true;
            self.burst(Pool::NewPb);
        }
        if !self.enabled {
            return;
        }

        let mut queue = std::mem::take(&mut self.queue);
        queue.retain_mut(|p| {
            p.delay -= dt;
            if p.delay > 0.0 {
                return true;
            }
            if self.try_spawn(p.text, p.premium) {
                return false;
            }
            p.retries += 1;
            p.delay += DEFER;
            p.retries <= MAX_RETRIES
        });
        self.queue = queue;

        if height_m >= AMBIENT_MIN_M {
            self.ambient_t -= dt;
            if self.ambient_t <= 0.0 {
                self.ambient_t = ambient_interval(viewers, &mut self.rng);
                self.ambient();
            }
        }
    }

    /// Report a gameplay trigger; cooldowns and chances follow the trigger table.
    pub fn event(&mut self, ev: ChatEvent) {
        if !self.enabled {
            return;
        }
        let fire = match ev {
            ChatEvent::Boost => {
                let streak = self
                    .last_boost
                    .is_some_and(|t| self.time - t <= STREAK_WINDOW);
                self.last_boost = Some(self.time);
                streak
            }
            ChatEvent::EnemyPop => {
                self.pops += 1;
                self.pops == 1 || self.rng.chance(0.5)
            }
            ChatEvent::PowerUp | ChatEvent::NearDeath => true,
        };
        if fire && self.time >= self.ready_at[ev.slot()] {
            self.ready_at[ev.slot()] = self.time + ev.cooldown();
            self.burst(ev.pool());
        }
    }

    /// Queue `pool.burst_size()` distinct lines, staggered like viewers reacting in waves.
    pub fn burst(&mut self, pool: Pool) {
        if !self.enabled {
            return;
        }
        let lines = pool.lines();
        let picks = self.memory.choose(pool, pool.burst_size(), &mut self.rng);
        let mut delay = 0.0;
        for (k, &i) in picks.iter().enumerate() {
            self.memory.remember(pool, i);
            if k > 0 {
                delay += self.rng.range_f32(BURST_GAP_MIN, BURST_GAP_MAX);
            }
            self.queue.push(Pending {
                text: lines[i],
                delay,
                retries: 0,
                premium: pool.premium_chance(),
            });
        }
        self.ambient_t = self.ambient_t.max(delay + AMBIENT_AFTER_BURST);
    }

    /// One ambient line, skipped (and not remembered) when every lane is busy.
    fn ambient(&mut self) {
        let pool = Pool::Ambient;
        let base = pool.lines().len();
        let total = base + self.bg_ambient.len();
        if total == 0 {
            return;
        }
        let ring = self.memory.recent(pool);
        let mut fresh: Vec<usize> = (0..total).filter(|i| !ring.contains(i)).collect();
        self.rng.shuffle(&mut fresh);
        if fresh.is_empty() {
            fresh.extend(ring.iter().copied());
        }
        let i = fresh[0];
        let line = if i < base {
            pool.lines()[i]
        } else {
            self.bg_ambient[i - base]
        };
        if self.try_spawn(line, pool.premium_chance()) {
            self.memory.remember(pool, i);
        }
    }

    fn lane_free(&self, lane: usize, speed: f32) -> bool {
        self.comments.iter().filter(|c| c.lane == lane).all(|c| {
            let right = c.right();
            if right + GAP >= ENTRY_X {
                return false;
            }
            if speed <= c.speed {
                return true;
            }
            // `c` must leave the screen before the newcomer closes the gap.
            let exit_time = (right - EXIT_X) / c.speed;
            let catch_time = (ENTRY_X - right - GAP) / (speed - c.speed);
            exit_time <= catch_time
        })
    }

    fn try_spawn(&mut self, text: &'static str, premium: f32) -> bool {
        if self.comments.len() >= MAX_ACTIVE {
            return false;
        }
        let r = self.rng.next_f32();
        let size = if r < 0.75 {
            17.0
        } else if r < 0.90 {
            15.0
        } else {
            20.0
        };
        let width = text_width(text, size);
        let dur = self.rng.range_f32(DUR_MIN, DUR_MAX);
        let speed = (ENTRY_X - EXIT_X + width) / dur;
        let mut lanes: [usize; LANES] = std::array::from_fn(|i| i);
        self.rng.shuffle(&mut lanes);
        let Some(lane) = lanes.into_iter().find(|&l| self.lane_free(l, speed)) else {
            return false;
        };
        let jitter = self.rng.range_f32(-LANE_JITTER, LANE_JITTER);
        let lo = BAND_TOP + OUTLINE;
        let hi = BAND_BOTTOM - size * (CAP + DESCENT) - OUTLINE;
        let y = (BAND_TOP + lane as f32 * LANE_H + jitter).clamp(lo, hi);
        let tint = if self.rng.chance(premium) {
            Tint::Premium(*self.rng.pick(&PREMIUM_COLORS))
        } else {
            Tint::Regular
        };
        self.comments.push(Comment {
            text,
            x: ENTRY_X,
            y,
            lane,
            width,
            speed,
            size,
            tint,
        });
        true
    }
}

/// Ambient spacing shrinks as the audience grows (~500 m and ~2000 m of climbing).
fn ambient_interval(viewers: u32, rng: &mut Rng) -> f32 {
    if viewers < 850 {
        rng.range_f32(5.5, 8.5)
    } else if viewers < 3400 {
        rng.range_f32(4.0, 6.5)
    } else {
        rng.range_f32(3.0, 5.2)
    }
}

/// Advance width of `s` in Liberation Sans Bold (Arial Bold metrics, 1/1000 em), so
/// lanes can be planned without a font handle.
pub fn text_width(s: &str, size: f32) -> f32 {
    let units: u32 = s.chars().map(glyph_units).sum();
    units as f32 / 1000.0 * size
}

fn glyph_units(c: char) -> u32 {
    match c {
        ' ' | '.' | ',' | '/' | 'I' | 'i' | 'j' | 'l' => 278,
        '\'' => 238,
        '!' | '-' | '(' | ')' | ':' | 'f' | 't' => 333,
        'r' => 389,
        'z' => 500,
        '0'..='9' | 'J' | 'a' | 'c' | 'e' | 'k' | 's' | 'v' | 'x' | 'y' => 556,
        '?' | 'F' | 'L' | 'T' | 'Z' | 'b' | 'd' | 'g' | 'h' | 'n' | 'o' | 'p' | 'q' | 'u' => 611,
        'E' | 'P' | 'S' | 'V' | 'X' | 'Y' => 667,
        'G' | 'O' | 'Q' | 'w' => 778,
        'M' => 833,
        'm' => 889,
        'W' => 944,
        _ => 722,
    }
}

/// Draw the stream over the background (callers keep it below gameplay entities).
pub fn draw(d: &Danmaku, fonts: &Fonts) {
    for c in &d.comments {
        let (fill, outline_a) = match c.tint {
            Tint::Regular => (
                pal::with_alpha(pal::WHITE, REGULAR_ALPHA),
                REGULAR_OUTLINE_ALPHA,
            ),
            Tint::Premium(col) => (pal::with_alpha(col, PREMIUM_ALPHA), PREMIUM_OUTLINE_ALPHA),
        };
        let outline = pal::with_alpha(OUTLINE_INK, stamp_alpha(outline_a));
        render::draw_text(
            &fonts.bold,
            c.text,
            c.size,
            v2(c.x, c.y),
            fill,
            Align::Left,
            Some((outline, OUTLINE)),
        );
    }
}

/// Per-stamp alpha so ~4 overlapping outline stamps add up to `target` on the rim.
fn stamp_alpha(target: f32) -> f32 {
    1.0 - (1.0 - target).powf(0.25)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn run(d: &mut Danmaku, secs: f32, height: u32, check: &mut impl FnMut(&Danmaku)) {
        for _ in 0..(secs / DT) as usize {
            d.update(DT, height, 0, 4000);
            check(d);
        }
    }

    fn assert_no_overlap(d: &Danmaku) {
        assert!(d.comments.len() <= MAX_ACTIVE);
        for (i, a) in d.comments.iter().enumerate() {
            assert!(a.top() >= BAND_TOP && a.bottom() <= BAND_BOTTOM, "{a:?}");
            for b in &d.comments[i + 1..] {
                if a.lane == b.lane {
                    let apart = a.right() <= b.x || b.right() <= a.x;
                    assert!(apart, "overlap: {a:?} / {b:?}");
                }
            }
        }
    }

    #[test]
    fn heavy_traffic_never_overlaps_and_stays_in_band() {
        for seed in 1..6 {
            let mut d = Danmaku::new(seed);
            let mut max_seen = 0;
            for k in 0..40 {
                let pool = [Pool::M5000, Pool::NewPb, Pool::Ambient, Pool::M7500][k % 4];
                d.burst(pool);
                run(&mut d, 0.7, 3000, &mut |d| {
                    assert_no_overlap(d);
                    max_seen = max_seen.max(d.comments.len());
                });
            }
            assert!(max_seen >= 8, "seed {seed}: only {max_seen} on screen");
        }
    }

    #[test]
    fn lane_rule_blocks_entry_and_catch_up() {
        let mut d = Danmaku::new(1);
        d.comments.push(Comment {
            text: "www",
            x: 300.0,
            y: 70.0,
            lane: 0,
            width: 50.0,
            speed: 120.0,
            size: 17.0,
            tint: Tint::Regular,
        });
        assert!(d.lane_free(0, 100.0));
        // A much faster comment would catch the slow one before it leaves.
        assert!(!d.lane_free(0, 400.0));
        d.comments[0].x = 420.0;
        assert!(!d.lane_free(0, 100.0), "right edge not clear yet");
        assert!(d.lane_free(1, 400.0));
    }

    #[test]
    fn bursts_never_repeat_a_line() {
        let mut d = Danmaku::new(9);
        for pool in [Pool::M5000, Pool::M7500, Pool::NewPb, Pool::M250] {
            for _ in 0..6 {
                d.queue.clear();
                d.burst(pool);
                let texts: Vec<_> = d.queue.iter().map(|p| p.text).collect();
                assert_eq!(texts.len(), pool.burst_size());
                for (i, t) in texts.iter().enumerate() {
                    assert!(!texts[..i].contains(t), "{pool:?} repeated {t}");
                }
            }
        }
    }

    #[test]
    fn burst_cascade_is_staggered() {
        let mut d = Danmaku::new(4);
        d.burst(Pool::M1000);
        let delays: Vec<f32> = d.queue.iter().map(|p| p.delay).collect();
        assert_eq!(delays[0], 0.0);
        for w in delays.windows(2) {
            let gap = w[1] - w[0];
            assert!((BURST_GAP_MIN..=BURST_GAP_MAX).contains(&gap), "{gap}");
        }
        assert!(d.ambient_t >= delays[delays.len() - 1] + AMBIENT_AFTER_BURST);
    }

    /// Spawned + still-queued comment lines.
    fn lines_in_flight(d: &Danmaku) -> Vec<&'static str> {
        let queued = d.queue.iter().map(|p| p.text);
        d.comments.iter().map(|c| c.text).chain(queued).collect()
    }

    /// One run that reaches `height`; returns the milestone lines it queued.
    fn milestone_run(
        memory: ChatMemory,
        seed: u64,
        height: u32,
    ) -> (Vec<&'static str>, ChatMemory) {
        let mut d = Danmaku::new(seed);
        d.set_memory(memory);
        d.update(DT, height, 0, 100);
        (lines_in_flight(&d), d.take_memory())
    }

    #[test]
    fn consecutive_runs_get_fresh_milestone_lines() {
        let mut memory = ChatMemory::default();
        let (first, m) = milestone_run(memory, 1, 250);
        memory = m;
        let (second, m) = milestone_run(memory, 1, 250);
        memory = m;
        assert_eq!(first.len(), 4);
        for t in &second {
            assert!(!first.contains(t), "250m replayed {t}");
        }
        let (third, _) = milestone_run(memory, 1, 250);
        for t in &third {
            assert!(!second.contains(t), "250m replayed {t}");
        }
        let ring = milestone_run(ChatMemory::default(), 2, 500).1;
        assert_eq!(ring.recent(Pool::M500).len(), 5);
        assert_eq!(ring.recent(Pool::M250).len(), 4);
        assert!(ring.recent(Pool::M1000).is_empty());
    }

    #[test]
    fn milestones_and_pb_fire_once() {
        let mut d = Danmaku::new(3);
        d.update(DT, 260, 200, 500);
        let n = lines_in_flight(&d).len();
        assert_eq!(n, Pool::M250.burst_size() + Pool::NewPb.burst_size());
        for _ in 0..600 {
            d.update(DT, 270, 200, 500);
        }
        assert!(d.queue.is_empty());
        assert_eq!(d.memory.recent(Pool::NewPb).len(), 5);
        let mut low = Danmaku::new(3);
        low.update(DT, 60, 50, 100);
        assert!(low.queue.is_empty(), "PB needs a prior best >= 100m");
    }

    #[test]
    fn event_cooldowns_and_streaks() {
        let mut d = Danmaku::new(5);
        d.event(ChatEvent::Boost);
        assert!(d.queue.is_empty(), "a single spring is not a streak");
        d.event(ChatEvent::Boost);
        assert_eq!(d.queue.len(), 3);
        d.event(ChatEvent::Boost);
        assert_eq!(d.queue.len(), 3, "cooldown");
        d.event(ChatEvent::EnemyPop);
        assert_eq!(d.queue.len(), 5, "first pop always comments");
        d.event(ChatEvent::PowerUp);
        d.event(ChatEvent::PowerUp);
        assert_eq!(d.queue.len(), 9);
        for _ in 0..(8.1 / DT) as usize {
            d.update(DT, 0, 0, 0);
        }
        d.event(ChatEvent::NearDeath);
        d.event(ChatEvent::PowerUp);
        assert_eq!(d.queue.len(), 8);
    }

    #[test]
    fn ambient_trickle_needs_height() {
        let mut d = Danmaku::new(6);
        run(&mut d, 20.0, 10, &mut |d| assert!(d.comments.is_empty()));
        let mut seen = 0;
        run(&mut d, 20.0, 40, &mut |d| seen = seen.max(d.comments.len()));
        assert!(seen >= 1);
        assert!(d.memory.recent(Pool::Ambient).len() >= 2);
    }

    #[test]
    fn disabled_spawns_nothing() {
        let mut d = Danmaku::new(7);
        d.set_enabled(false);
        d.burst(Pool::M1000);
        d.event(ChatEvent::PowerUp);
        d.event(ChatEvent::EnemyPop);
        for h in (0..8000).step_by(10) {
            d.update(DT, h, 100, 9000);
        }
        assert!(d.comments.is_empty() && d.queue.is_empty());
        assert!(d.memory.recent(Pool::M250).is_empty());
        d.set_enabled(true);
        d.update(DT, 8000, 100, 9000);
        assert!(d.queue.is_empty(), "passed milestones do not replay");
    }

    #[test]
    fn text_width_matches_metrics() {
        assert!((text_width("www", 17.0) - 3.0 * 0.778 * 17.0).abs() < 1e-3);
        assert!(text_width("1000M VERIFIED!!", 20.0) < 480.0 - GAP);
    }
}
