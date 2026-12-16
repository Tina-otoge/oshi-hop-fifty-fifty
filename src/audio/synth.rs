//! Pure chiptune synthesis: oscillators, envelopes, filters, and a tiny
//! step sequencer that renders a [`Song`] into a seamless i16 loop.

pub const SAMPLE_RATE: u32 = 44100;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wave {
    /// Pulse wave; the value is the duty cycle (0.125, 0.25, 0.5).
    Square(f32),
    Triangle,
    Saw,
    Sine,
    Noise,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Filter {
    None,
    /// One-pole low-pass, cutoff in Hz.
    Low(f32),
    /// One-pole high-pass, cutoff in Hz.
    High(f32),
}

/// Times in seconds, `sustain` is a level in 0..=1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adsr {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
}

impl Adsr {
    pub const fn new(attack: f32, decay: f32, sustain: f32, release: f32) -> Self {
        Self {
            attack,
            decay,
            sustain,
            release,
        }
    }

    /// Envelope level at time `t` for a note gated for `gate` seconds.
    pub fn level(&self, t: f32, gate: f32) -> f32 {
        if t < 0.0 {
            return 0.0;
        }
        if t < gate {
            return self.held_level(t);
        }
        let from = self.held_level(gate);
        let r = t - gate;
        if r >= self.release || self.release <= 0.0 {
            0.0
        } else {
            from * (1.0 - r / self.release)
        }
    }

    fn held_level(&self, t: f32) -> f32 {
        if t < self.attack {
            return t / self.attack;
        }
        let d = t - self.attack;
        if d < self.decay {
            1.0 - (1.0 - self.sustain) * (d / self.decay)
        } else {
            self.sustain
        }
    }
}

pub fn note_freq(midi: u8) -> f32 {
    440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0)
}

/// Parses a note name like `C4`, `F#5`, `Bb2` into a MIDI number (C4 = 60).
pub fn parse_note(name: &str) -> Option<u8> {
    let mut chars = name.chars();
    let base: i32 = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (accidental, octave) = if let Some(o) = rest.strip_prefix('#') {
        (1, o)
    } else if let Some(o) = rest.strip_prefix('b') {
        (-1, o)
    } else {
        (0, rest)
    };
    let octave: i32 = octave.parse().ok()?;
    u8::try_from((octave + 1) * 12 + base + accidental).ok()
}

/// Small deterministic xorshift for noise, so renders are reproducible.
#[derive(Clone, Copy, Debug)]
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    pub fn sample(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// PolyBLEP residual to soften the discontinuities of square/saw waves.
fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Band-limited-ish oscillator value for phase `p` in [0, 1) and phase step `dt`.
pub fn osc(wave: Wave, p: f32, dt: f32, noise: &mut Noise) -> f32 {
    match wave {
        Wave::Square(duty) => {
            let mut v = if p < duty { 1.0 } else { -1.0 };
            v += poly_blep(p, dt);
            v -= poly_blep((p - duty).rem_euclid(1.0), dt);
            v
        }
        Wave::Saw => 2.0 * p - 1.0 - poly_blep(p, dt),
        Wave::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
        Wave::Sine => (p * std::f32::consts::TAU).sin(),
        Wave::Noise => noise.sample(),
    }
}

/// One-pole filter state.
#[derive(Clone, Copy, Debug)]
pub struct OnePole {
    filter: Filter,
    a: f32,
    z: f32,
}

impl OnePole {
    pub fn new(filter: Filter, sr: u32) -> Self {
        let cutoff = match filter {
            Filter::None => 0.0,
            Filter::Low(c) | Filter::High(c) => c,
        };
        let a = 1.0 - (-std::f32::consts::TAU * cutoff / sr as f32).exp();
        Self { filter, a, z: 0.0 }
    }

    pub fn process(&mut self, x: f32) -> f32 {
        match self.filter {
            Filter::None => x,
            Filter::Low(_) => {
                self.z += self.a * (x - self.z);
                self.z
            }
            Filter::High(_) => {
                self.z += self.a * (x - self.z);
                x - self.z
            }
        }
    }
}

/// A single synthesized sound: one oscillator with optional exponential pitch
/// sweep, vibrato, envelope and filter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    pub wave: Wave,
    pub freq: f32,
    pub freq_end: f32,
    /// Seconds over which the pitch glides from `freq` to `freq_end`.
    pub sweep_time: f32,
    /// (rate in Hz, depth in semitones).
    pub vibrato: (f32, f32),
    /// Seconds the note is held before the release stage.
    pub gate: f32,
    pub env: Adsr,
    pub gain: f32,
    pub filter: Filter,
    pub seed: u32,
}

impl Voice {
    pub fn new(wave: Wave, freq: f32, gate: f32, env: Adsr, gain: f32) -> Self {
        Self {
            wave,
            freq,
            freq_end: freq,
            sweep_time: 0.0,
            vibrato: (0.0, 0.0),
            gate,
            env,
            gain,
            filter: Filter::None,
            seed: 1,
        }
    }

    pub fn sweep(mut self, to: f32, time: f32) -> Self {
        self.freq_end = to;
        self.sweep_time = time;
        self
    }

    pub fn vibrato(mut self, rate: f32, depth_semitones: f32) -> Self {
        self.vibrato = (rate, depth_semitones);
        self
    }

    pub fn filter(mut self, filter: Filter) -> Self {
        self.filter = filter;
        self
    }

    pub fn seed(mut self, seed: u32) -> Self {
        self.seed = seed;
        self
    }

    pub fn duration(&self) -> f32 {
        self.gate + self.env.release
    }

    pub fn len_samples(&self, sr: u32) -> usize {
        (self.duration() * sr as f32).ceil() as usize
    }

    fn freq_at(&self, t: f32) -> f32 {
        let mut f = self.freq;
        if self.sweep_time > 0.0 && self.freq_end != self.freq {
            let k = (t / self.sweep_time).min(1.0);
            f *= (self.freq_end / self.freq).powf(k);
        }
        let (rate, depth) = self.vibrato;
        if depth != 0.0 {
            let semis = depth * (std::f32::consts::TAU * rate * t).sin();
            f *= 2f32.powf(semis / 12.0);
        }
        f
    }

    /// Adds this voice into `out` starting at sample `start` (clipped to `out`).
    pub fn render_into(&self, out: &mut [f32], start: usize, sr: u32) {
        let srf = sr as f32;
        let mut noise = Noise::new(self.seed);
        let mut filt = OnePole::new(self.filter, sr);
        let mut phase = 0.0f32;
        let end = (start + self.len_samples(sr)).min(out.len());
        for (i, slot) in out[start.min(end)..end].iter_mut().enumerate() {
            let t = i as f32 / srf;
            let dt = (self.freq_at(t) / srf).min(0.5);
            let v = osc(self.wave, phase, dt, &mut noise);
            phase = (phase + dt).fract();
            *slot += filt.process(v) * self.env.level(t, self.gate) * self.gain;
        }
    }
}

/// Stateless soft-knee limiter: linear below 0.7, tanh-compressed above,
/// asymptotically approaching 1.0.
pub fn soft_limit(x: f32) -> f32 {
    const T: f32 = 0.7;
    let a = x.abs();
    if a <= T {
        x
    } else {
        x.signum() * (T + (1.0 - T) * ((a - T) / (1.0 - T)).tanh())
    }
}

/// Converts float samples to i16 through the soft limiter with headroom.
pub fn to_i16(samples: &[f32]) -> Vec<i16> {
    const HEADROOM: f32 = 0.94;
    samples
        .iter()
        .map(|&x| (soft_limit(x) * HEADROOM * f32::from(i16::MAX)).round() as i16)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pitch {
    Midi(u8),
    Kick,
    Snare,
    Hat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteEvent {
    /// Start position in sequencer steps (sixteenth notes in 4/4).
    pub step: u32,
    pub len: u32,
    pub pitch: Pitch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Instrument {
    pub wave: Wave,
    pub env: Adsr,
    pub gain: f32,
    pub filter: Filter,
    /// Fraction of the note length that is held before release (staccato < 1).
    pub gate: f32,
    /// Semitone offset applied to every note.
    pub transpose: i8,
}

impl Instrument {
    pub const fn new(wave: Wave, env: Adsr, gain: f32) -> Self {
        Self {
            wave,
            env,
            gain,
            filter: Filter::None,
            gate: 0.9,
            transpose: 0,
        }
    }

    pub const fn filter(mut self, filter: Filter) -> Self {
        self.filter = filter;
        self
    }

    pub const fn gate(mut self, gate: f32) -> Self {
        self.gate = gate;
        self
    }

    pub const fn transpose(mut self, semitones: i8) -> Self {
        self.transpose = semitones;
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub inst: Instrument,
    pub notes: Vec<NoteEvent>,
}

impl Channel {
    pub fn new(inst: Instrument) -> Self {
        Self {
            inst,
            notes: Vec::new(),
        }
    }

    /// Appends `pattern` starting at `step`; returns the step right after it.
    ///
    /// Tokens are space separated: `NOTE:len` (e.g. `F#5:2`), a bare `NOTE`
    /// (1 step), `-`/`.` (1-step rest), `-:len` (rest), `K`/`S`/`H` drums.
    pub fn push(&mut self, mut step: u32, pattern: &str) -> u32 {
        for token in pattern.split_whitespace() {
            let (name, len) = match token.split_once(':') {
                Some((n, l)) => (n, l.parse().unwrap_or(1)),
                None => (token, 1),
            };
            if let Some(pitch) = parse_pitch(name) {
                self.notes.push(NoteEvent { step, len, pitch });
            } else {
                debug_assert!(name == "-" || name == ".", "bad token {token:?}");
            }
            step += len;
        }
        step
    }
}

fn parse_pitch(name: &str) -> Option<Pitch> {
    match name {
        "K" => Some(Pitch::Kick),
        "S" => Some(Pitch::Snare),
        "H" => Some(Pitch::Hat),
        _ => parse_note(name).map(Pitch::Midi),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub bpm: f32,
    /// Sixteenth-note steps per 4/4 bar (normally 16).
    pub steps_per_bar: u32,
    pub bars: u32,
    /// Loop region in sequencer steps: steps before `loop_start` are the intro
    /// (played once), `[loop_start, loop_end)` repeats. `loop_end == 0` means
    /// "up to the end"; a song with no markers has `loop_start == 0`, so it
    /// loops whole as before.
    pub loop_start: u32,
    pub loop_end: u32,
    pub channels: Vec<Channel>,
}

impl Song {
    pub fn total_steps(&self) -> u32 {
        self.steps_per_bar * self.bars
    }

    pub fn intro_steps(&self) -> u32 {
        self.loop_start.min(self.total_steps())
    }

    pub fn body_steps(&self) -> u32 {
        self.loop_end_steps() - self.intro_steps()
    }

    fn loop_end_steps(&self) -> u32 {
        let end = if self.loop_end == 0 {
            self.total_steps()
        } else {
            self.loop_end
        };
        end.clamp(self.intro_steps(), self.total_steps())
    }

    pub fn intro_seconds(&self) -> f32 {
        self.intro_steps() as f32 * self.step_seconds()
    }

    pub fn body_seconds(&self) -> f32 {
        self.body_steps() as f32 * self.step_seconds()
    }

    /// Samples in the one-shot intro.
    pub fn intro_len(&self, sr: u32) -> usize {
        samples_for(self.step_samples(sr), self.intro_steps())
    }

    /// Samples in the looping body. Derived from the pass length so the two
    /// halves add up to exactly [`Song::pass_len`] (no lost sample at the join).
    pub fn body_len(&self, sr: u32) -> usize {
        self.pass_len(sr).saturating_sub(self.intro_len(sr))
    }

    /// Samples in one whole pass: intro then body once.
    pub fn pass_len(&self, sr: u32) -> usize {
        samples_for(self.step_samples(sr), self.total_steps())
    }

    pub fn step_seconds(&self) -> f32 {
        240.0 / self.bpm / self.steps_per_bar as f32
    }

    pub fn loop_seconds(&self) -> f32 {
        self.total_steps() as f32 * self.step_seconds()
    }

    /// Exact length of one whole pass (intro + body) in samples.
    pub fn loop_len(&self, sr: u32) -> usize {
        self.pass_len(sr)
    }

    /// Exact (fractional) length of one step in samples.
    pub fn step_samples(&self, sr: u32) -> f64 {
        // A step is half an eighth note (DESIGN §4: 1 step = 1/16 in 4/4), so
        // one step is 15/bpm seconds whatever the meter; the importer adjusts
        // `bpm` for non-4/4 meters to keep written note lengths.
        let bar = 240.0 / f64::from(self.bpm) * f64::from(sr);
        bar / f64::from(self.steps_per_bar)
    }
}

/// Rounds a step count to whole samples. The loop point must land on exactly
/// the same sample as step 0 of a pass, so every derived length goes through
/// this one rounding.
fn samples_for(step_samples: f64, steps: u32) -> usize {
    (f64::from(steps) * step_samples).round() as usize
}

/// Voices for one drum hit. `gain` scales the kit, `seed` varies the noise.
pub fn drum_voices(pitch: Pitch, gain: f32, seed: u32) -> Vec<Voice> {
    let quick = |decay: f32, release: f32| Adsr::new(0.001, decay, 0.0, release);
    match pitch {
        Pitch::Kick => vec![
            Voice::new(Wave::Sine, 150.0, 0.05, quick(0.05, 0.01), gain).sweep(45.0, 0.06),
            Voice::new(Wave::Noise, 1.0, 0.004, quick(0.004, 0.002), gain * 0.25)
                .filter(Filter::Low(2000.0))
                .seed(seed),
        ],
        Pitch::Snare => vec![
            Voice::new(Wave::Noise, 1.0, 0.045, quick(0.045, 0.01), gain * 0.6)
                .filter(Filter::High(900.0))
                .seed(seed),
            Voice::new(Wave::Triangle, 200.0, 0.03, quick(0.03, 0.01), gain * 0.5)
                .sweep(140.0, 0.04),
        ],
        Pitch::Hat => vec![
            Voice::new(Wave::Noise, 1.0, 0.014, quick(0.014, 0.006), gain * 0.35)
                .filter(Filter::High(6000.0))
                .seed(seed),
        ],
        Pitch::Midi(_) => Vec::new(),
    }
}

/// All voices of a song with their start sample, for `passes` back-to-back loops.
#[cfg(test)]
fn schedule(song: &Song, sr: u32, passes: usize) -> Vec<(usize, Voice)> {
    let loop_len = song.loop_len(sr);
    let mut out = Vec::new();
    for pass in 0..passes {
        for (start, v) in region_voices(song, sr, 0, song.total_steps()) {
            out.push((pass * loop_len + start, v));
        }
    }
    out
}

/// Voices of notes starting in steps `from_step..to_step`, with start samples
/// relative to `from_step`.
fn region_voices(song: &Song, sr: u32, from_step: u32, to_step: u32) -> Vec<(usize, Voice)> {
    let step_samples = song.step_samples(sr);
    let step_secs = song.step_seconds();
    let mut out = Vec::new();
    for (ci, ch) in song.channels.iter().enumerate() {
        let inst = ch.inst;
        for (ni, n) in ch.notes.iter().enumerate() {
            if n.step < from_step || n.step >= to_step {
                continue;
            }
            let seed = (ci as u32 + 1) * 7919 + ni as u32 * 104_729;
            let offset = (f64::from(n.step - from_step) * step_samples).round() as usize;
            let voices = match n.pitch {
                Pitch::Midi(m) => {
                    let midi = i32::from(m) + i32::from(inst.transpose);
                    let freq = note_freq(midi.clamp(0, 127) as u8);
                    let gate = n.len as f32 * step_secs * inst.gate;
                    let v = Voice::new(inst.wave, freq, gate, inst.env, inst.gain);
                    vec![v.filter(inst.filter).seed(seed)]
                }
                drum => drum_voices(drum, inst.gain, seed),
            };
            for v in voices {
                out.push((offset, v));
            }
        }
    }
    out
}

/// Mixes `passes` consecutive loops into a float buffer including release tails.
#[cfg(test)]
fn mix(song: &Song, sr: u32, passes: usize) -> Vec<f32> {
    let voices = schedule(song, sr, passes);
    let end = voices
        .iter()
        .map(|(s, v)| s + v.len_samples(sr))
        .max()
        .unwrap_or(0);
    let mut buf = vec![0.0f32; end.max(song.loop_len(sr) * passes)];
    for (start, v) in &voices {
        v.render_into(&mut buf, *start, sr);
    }
    buf
}

/// Mixes one pass of the steps `from_step..to_step`, including the release
/// tails of the notes in it.
fn mix_region(song: &Song, sr: u32, from_step: u32, to_step: u32) -> Vec<f32> {
    let voices = region_voices(song, sr, from_step, to_step);
    let region_len = (f64::from(to_step - from_step) * song.step_samples(sr)).round() as usize;
    let end = voices
        .iter()
        .map(|(s, v)| s + v.len_samples(sr))
        .max()
        .unwrap_or(0);
    let mut buf = vec![0.0f32; end.max(region_len)];
    for (start, v) in &voices {
        v.render_into(&mut buf, *start, sr);
    }
    buf
}

/// The loop body as floats, exactly `body_len` samples. Release tails that
/// spill past the loop end are folded back onto its start.
fn render_loop_f32(song: &Song, sr: u32) -> Vec<f32> {
    let len = song.body_len(sr);
    if len == 0 {
        return Vec::new();
    }
    let end_step = song.intro_steps() + song.body_steps();
    let buf = mix_region(song, sr, song.intro_steps(), end_step);
    let mut out = buf[..len].to_vec();
    for (i, x) in buf[len..].iter().enumerate() {
        out[i % len] += x;
    }
    out
}

/// Renders one full pass: the intro, then the loop body once. The body is the
/// same seamless buffer [`render_loop`] returns, so a marked song can also be
/// played whole.
pub fn render_song(song: &Song, sr: u32) -> Vec<i16> {
    let pass_len = song.pass_len(sr);
    if pass_len == 0 {
        return Vec::new();
    }
    if song.intro_steps() == 0 {
        return to_i16(&render_loop_f32(song, sr));
    }
    let intro_len = song.intro_len(sr);
    let intro = mix_region(song, sr, 0, song.intro_steps());
    let body = render_loop_f32(song, sr);
    let mut out = vec![0.0f32; pass_len];
    for (i, x) in intro.iter().enumerate().take(pass_len) {
        out[i] += x;
    }
    for (i, x) in body.iter().enumerate() {
        out[intro_len + i] += x;
    }
    to_i16(&out)
}

/// The one-shot intro: every note starting before the loop point, rendered
/// from step 0 with its full release tail. Longer than `intro_len` when a tail
/// rings past the loop point, so playback can overlap the body's start.
pub fn render_intro(song: &Song, sr: u32) -> Vec<i16> {
    if song.intro_steps() == 0 {
        return Vec::new();
    }
    to_i16(&mix_region(song, sr, 0, song.intro_steps()))
}

/// The looping body, exactly `body_len` samples, seamless when looped.
pub fn render_loop(song: &Song, sr: u32) -> Vec<i16> {
    to_i16(&render_loop_f32(song, sr))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn demo() -> Song {
        let lead = Instrument::new(Wave::Square(0.25), Adsr::new(0.005, 0.08, 0.7, 0.05), 0.3);
        let mut ch = Channel::new(lead);
        // Last note is held to the very end so its release spills over the seam.
        ch.push(0, "C5:4 E5:4 G5:4 C6:4");
        let kit = Instrument::new(Wave::Noise, Adsr::new(0.0, 0.0, 0.0, 0.0), 0.5);
        let mut drums = Channel::new(kit);
        drums.push(0, "K - H - S - H - K - H - S - H H");
        Song {
            bpm: 120.0,
            steps_per_bar: 16,
            bars: 1,
            loop_start: 0,
            loop_end: 16,
            channels: vec![ch, drums],
        }
    }

    #[test]
    fn parses_note_names() {
        assert_eq!(parse_note("C4"), Some(60));
        assert_eq!(parse_note("A4"), Some(69));
        assert_eq!(parse_note("F#5"), Some(78));
        assert_eq!(parse_note("Bb2"), Some(46));
        assert_eq!(parse_note("B1"), Some(35));
        assert_eq!(parse_note("X4"), None);
        assert!((note_freq(69) - 440.0).abs() < 1e-3);
        assert!((note_freq(57) - 220.0).abs() < 1e-3);
    }

    #[test]
    fn push_counts_steps() {
        let inst = Instrument::new(Wave::Triangle, Adsr::new(0.0, 0.0, 1.0, 0.0), 1.0);
        let mut ch = Channel::new(inst);
        let end = ch.push(16, "E5:2 -:4 G5 . K");
        assert_eq!(end, 16 + 2 + 4 + 1 + 1 + 1);
        assert_eq!(ch.notes.len(), 3);
        assert_eq!(ch.notes[1].step, 22);
        assert_eq!(ch.notes[2].pitch, Pitch::Kick);
    }

    #[test]
    fn envelope_shape() {
        let env = Adsr::new(0.01, 0.1, 0.5, 0.2);
        assert_eq!(env.level(0.0, 1.0), 0.0);
        assert!((env.level(0.01, 1.0) - 1.0).abs() < 1e-4);
        assert!((env.level(0.5, 1.0) - 0.5).abs() < 1e-4);
        assert!((env.level(1.1, 1.0) - 0.25).abs() < 1e-4);
        assert_eq!(env.level(1.3, 1.0), 0.0);
    }

    #[test]
    fn low_pass_smooths() {
        let mut lp = OnePole::new(Filter::Low(500.0), SAMPLE_RATE);
        let mut hp = OnePole::new(Filter::High(500.0), SAMPLE_RATE);
        let (mut l, mut h) = (0.0, 0.0);
        for _ in 0..SAMPLE_RATE {
            l = lp.process(1.0);
            h = hp.process(1.0);
        }
        assert!((l - 1.0).abs() < 1e-3, "DC passes the low-pass");
        assert!(h.abs() < 1e-3, "DC is removed by the high-pass");
    }

    #[test]
    fn render_has_exact_length_and_headroom() {
        let song = demo();
        let pcm = render_song(&song, SAMPLE_RATE);
        assert_eq!(pcm.len(), (SAMPLE_RATE as f32 * 2.0) as usize);
        assert_eq!(pcm.len(), song.loop_len(SAMPLE_RATE));
        let peak = pcm.iter().map(|s| i32::from(*s).abs()).max().unwrap();
        assert!(peak > 1000);
        assert!(f64::from(peak) < 0.97 * f64::from(i16::MAX));
    }

    #[test]
    fn loop_seam_matches_continuous_playback() {
        let song = demo();
        assert_seamless(&song);
    }

    /// The folded loop must equal the second loop of a continuous two-pass
    /// render, i.e. looping it sounds exactly like the song repeating. For a
    /// song with an intro, the looping body is what is compared.
    pub(crate) fn assert_seamless(song: &Song) {
        let sr = SAMPLE_RATE;
        assert_eq!(song.intro_steps(), 0, "compare the body of a marked song");
        let len = song.loop_len(sr);
        let looped = render_song(song, sr);
        let twice = to_i16(&mix(song, sr, 2)[len..2 * len]);
        let worst = looped
            .iter()
            .zip(&twice)
            .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
            .max()
            .unwrap();
        assert!(
            worst <= 2,
            "loop differs from continuous playback by {worst}"
        );
    }

    /// A one-bar intro plus a one-bar loop; the last note rings over the seam.
    fn looped() -> Song {
        let lead = Instrument::new(Wave::Square(0.25), Adsr::new(0.005, 0.08, 0.7, 0.1), 0.3);
        let mut ch = Channel::new(lead);
        ch.push(0, "C4:8 E4:8 G4:8 C5:8");
        Song {
            bpm: 120.0,
            steps_per_bar: 16,
            bars: 2,
            loop_start: 16,
            loop_end: 32,
            channels: vec![ch],
        }
    }

    #[test]
    fn split_lengths_add_up_to_the_pass() {
        let song = looped();
        let sr = SAMPLE_RATE;
        assert_eq!(song.intro_steps(), 16);
        assert_eq!(song.body_steps(), 16);
        assert_eq!(song.intro_len(sr) + song.body_len(sr), song.pass_len(sr));
        let intro = render_intro(&song, sr);
        let body = render_loop(&song, sr);
        let whole = render_song(&song, sr);
        assert!(intro.len() >= song.intro_len(sr));
        assert_eq!(body.len(), song.body_len(sr));
        assert_eq!(whole.len(), song.pass_len(sr));
    }

    #[test]
    fn loop_body_wrap_is_seamless() {
        let song = looped();
        let sr = SAMPLE_RATE;
        let body = render_loop(&song, sr);
        let len = body.len();
        let interior = body
            .windows(2)
            .map(|w| (i32::from(w[1]) - i32::from(w[0])).unsigned_abs())
            .max()
            .unwrap();
        let seam = (i32::from(body[0]) - i32::from(body[len - 1])).unsigned_abs();
        assert!(
            seam <= interior,
            "body loop seam jumps {seam}, interior max {interior}"
        );
    }
}
