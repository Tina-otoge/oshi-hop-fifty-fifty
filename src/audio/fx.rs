//! Death music effects (owner request), pure DSP on 44.1 kHz mono samples:
//! - `tape_stop`: the BGM from the moment of death, its playback rate sagging with a
//!   wobble until it groans to a halt, like a dying tape deck.
//! - `lullaby`: the result-screen version of the loop: a little slower, a little higher,
//!   softened and gently warbling, looping seamlessly.

use std::f32::consts::TAU;

/// The BGM as a stream: `intro[..intro_len]` once, then `body` forever. A song without
/// a loop region has `intro_len == 0` and its whole length as the body.
pub struct Stream<'a> {
    pub intro: &'a [i16],
    pub intro_len: usize,
    pub body: &'a [i16],
}

impl Stream<'_> {
    fn at(&self, i: usize) -> f32 {
        let s = if i < self.intro_len.min(self.intro.len()) {
            self.intro[i]
        } else if self.body.is_empty() {
            0
        } else {
            self.body[(i - self.intro_len) % self.body.len()]
        };
        f32::from(s)
    }

    /// Linear interpolation between samples.
    fn lerp(&self, pos: f64) -> f32 {
        let i = pos.floor() as usize;
        let f = (pos - pos.floor()) as f32;
        self.at(i) * (1.0 - f) + self.at(i + 1) * f
    }
}

/// Length of the slowdown.
pub const TAPE_STOP_S: f32 = 2.4;
/// Playback rate the slowdown sags to.
const TAPE_STOP_END_RATE: f32 = 0.18;

/// The stream from sample `start` with the playback rate sagging from 1 to
/// [`TAPE_STOP_END_RATE`] (pitch falls with it), a slow wow on top, fading out at the end.
pub fn tape_stop(stream: &Stream, start: usize, sr: u32) -> Vec<i16> {
    let n = (TAPE_STOP_S * sr as f32) as usize;
    let mut out = Vec::with_capacity(n);
    let mut pos = start as f64;
    for k in 0..n {
        let t = k as f32 / n as f32;
        let sag = t.powf(1.4);
        let wow = 1.0 + 0.05 * t * (TAU * 2.3 * k as f32 / sr as f32).sin();
        let rate = (1.0 - (1.0 - TAPE_STOP_END_RATE) * sag) * wow;
        let gain = if t > 0.7 { (1.0 - t) / 0.3 } else { 1.0 };
        out.push(to_i16(stream.lerp(pos) * gain));
        pos += f64::from(rate);
    }
    out
}

/// Pitch of the lullaby relative to the BGM: two semitones up.
pub const LULLABY_PITCH: f32 = 1.122_462;
/// Tempo of the lullaby relative to the BGM.
pub const LULLABY_TEMPO: f32 = 0.88;
/// Longest stretch of the loop turned into a lullaby; longer loops are cut there.
const LULLABY_MAX_SOURCE_S: f32 = 60.0;
/// Crossfade at the lullaby's loop seam.
const LULLABY_SEAM_S: f32 = 0.12;

/// The loop `body` as a lullaby: [`LULLABY_PITCH`] higher and [`LULLABY_TEMPO`] as fast
/// (resampled for the pitch, then time-stretched back), with a slow tape warble, a soft
/// low-pass and a crossfaded seam so it loops cleanly.
pub fn lullaby(body: &[i16], sr: u32) -> Vec<i16> {
    let max = (LULLABY_MAX_SOURCE_S * sr as f32) as usize;
    let src = &body[..body.len().min(max)];
    if src.len() < sr as usize / 4 {
        return Vec::new();
    }
    // Resample: higher and faster, with a gentle warble in the read rate.
    let mut pitched = Vec::with_capacity((src.len() as f32 / LULLABY_PITCH) as usize + 1);
    let mut pos = 0.0f64;
    let mut k = 0usize;
    while (pos as usize) + 1 < src.len() {
        let i = pos as usize;
        let f = (pos - i as f64) as f32;
        pitched.push(f32::from(src[i]) * (1.0 - f) + f32::from(src[i + 1]) * f);
        let warble = 1.0 + 0.004 * (TAU * 0.55 * k as f32 / sr as f32).sin();
        pos += f64::from(LULLABY_PITCH * warble);
        k += 1;
    }
    let mut out = stretch(&pitched, LULLABY_PITCH / LULLABY_TEMPO, sr);
    soften(&mut out, sr);
    seam(&mut out, (LULLABY_SEAM_S * sr as f32) as usize);
    out.into_iter().map(|x| to_i16(x * 0.9)).collect()
}

/// WSOLA time stretch by `factor` (> 1 is longer), pitch unchanged: Hann-windowed
/// grains at a fixed output hop, each read near its nominal input position where it
/// best lines up with the previous grain's natural continuation.
fn stretch(x: &[f32], factor: f32, sr: u32) -> Vec<f32> {
    let win = (sr as usize / 22).next_power_of_two().max(256);
    let hop = win / 2;
    let tolerance = hop / 2;
    if x.len() < win + tolerance * 2 {
        return x.to_vec();
    }
    let window: Vec<f32> = (0..win)
        .map(|i| 0.5 - 0.5 * (TAU * i as f32 / win as f32).cos())
        .collect();
    let in_hop = hop as f32 / factor;
    let frames = ((x.len() - win - tolerance) as f32 / in_hop) as usize;
    let mut out = vec![0.0f32; frames * hop + win];
    let mut prev = 0usize;
    for k in 0..frames {
        let nominal = (k as f32 * in_hop) as usize;
        let pos = if k == 0 {
            0
        } else {
            best_match(x, prev + hop, nominal, tolerance, hop)
        };
        let dst = &mut out[k * hop..k * hop + win];
        for ((d, s), w) in dst.iter_mut().zip(&x[pos..pos + win]).zip(&window) {
            *d += s * w;
        }
        prev = pos;
    }
    out.truncate(frames * hop + hop);
    out
}

/// Start in `[nominal - tol, nominal + tol]` whose first `len` samples correlate best
/// with the samples at `target` (decimated, so the search stays cheap).
fn best_match(x: &[f32], target: usize, nominal: usize, tol: usize, len: usize) -> usize {
    const STEP: usize = 8;
    let lo = nominal.saturating_sub(tol);
    let hi = (nominal + tol).min(x.len().saturating_sub(len * 2 + 1));
    if target + len > x.len() || lo >= hi {
        return nominal.min(hi);
    }
    let reference = &x[target..target + len];
    let mut best = (f32::MIN, nominal.min(hi));
    let mut cand = lo;
    while cand <= hi {
        let (mut dot, mut energy) = (0.0f32, 1e-6f32);
        for j in (0..len).step_by(STEP) {
            let c = x[cand + j];
            dot += c * reference[j];
            energy += c * c;
        }
        let score = dot / energy.sqrt();
        if score > best.0 {
            best = (score, cand);
        }
        cand += 2;
    }
    best.1
}

/// One-pole low-pass at about 4 kHz: rounds off the chiptune edges.
fn soften(x: &mut [f32], sr: u32) {
    let a = 1.0 - (-TAU * 4000.0 / sr as f32).exp();
    let mut y = x.last().copied().unwrap_or(0.0);
    for s in x.iter_mut() {
        y += a * (*s - y);
        *s = y;
    }
}

/// Fold the last `n` samples over the first `n` with a crossfade, so the buffer loops
/// without a click.
fn seam(x: &mut Vec<f32>, n: usize) {
    if x.len() < n * 4 || n == 0 {
        return;
    }
    let tail = x.len() - n;
    for i in 0..n {
        let k = i as f32 / n as f32;
        x[i] = x[i] * k + x[tail + i] * (1.0 - k);
    }
    x.truncate(tail);
}

fn to_i16(x: f32) -> i16 {
    x.round().clamp(-32768.0, 32767.0) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 44_100;

    fn tone(freq: f32, secs: f32) -> Vec<i16> {
        (0..(secs * SR as f32) as usize)
            .map(|i| ((TAU * freq * i as f32 / SR as f32).sin() * 12_000.0) as i16)
            .collect()
    }

    /// Dominant frequency by counting rising zero crossings.
    fn freq_of(x: &[i16]) -> f32 {
        let ups = x.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
        ups as f32 * SR as f32 / x.len() as f32
    }

    #[test]
    fn stream_plays_the_intro_once_then_loops_the_body() {
        let intro = [1i16, 2, 3, 99];
        let body = [10i16, 20];
        let s = Stream {
            intro: &intro,
            intro_len: 3,
            body: &body,
        };
        let got: Vec<f32> = (0..8).map(|i| s.at(i)).collect();
        assert_eq!(got, [1.0, 2.0, 3.0, 10.0, 20.0, 10.0, 20.0, 10.0]);
    }

    #[test]
    fn tape_stop_starts_in_tune_then_sags_and_fades_out() {
        let body = tone(440.0, 4.0);
        let s = Stream {
            intro: &[],
            intro_len: 0,
            body: &body,
        };
        let out = tape_stop(&s, 1000, SR);
        assert_eq!(out.len(), (TAPE_STOP_S * SR as f32) as usize);
        let tenth = SR as usize / 10;
        let start = freq_of(&out[..tenth]);
        assert!((start - 440.0).abs() < 25.0, "{start}");
        let late = freq_of(&out[out.len() * 6 / 10..out.len() * 7 / 10]);
        assert!(late < 300.0, "{late}");
        assert!(out[out.len() - 10..].iter().all(|s| s.abs() < 200));
    }

    #[test]
    fn lullaby_is_higher_and_slower() {
        let body = tone(440.0, 3.0);
        let out = lullaby(&body, SR);
        let want_len = body.len() as f32 / LULLABY_TEMPO;
        let len = out.len() as f32;
        assert!(
            (len - want_len).abs() / want_len < 0.06,
            "{len} vs {want_len}"
        );
        let mid = &out[out.len() / 4..out.len() * 3 / 4];
        let f = freq_of(mid);
        let want = 440.0 * LULLABY_PITCH;
        assert!((f - want).abs() < 12.0, "{f} vs {want}");
    }

    #[test]
    fn lullaby_of_silence_or_nothing_is_quiet() {
        assert!(lullaby(&[], SR).is_empty());
        let out = lullaby(&vec![0; SR as usize], SR);
        assert!(out.iter().all(|&s| s == 0));
    }
}
