//! Band-energy analysis of rendered BGM buffers for the music visualizers: one
//! envelope frame per 1/30 s with 12 log-spaced bands from 40 Hz to 12 kHz, each
//! stored as one byte (about 21 KB per minute of audio). Levels are dB relative to
//! the loudest band of the same track, so quiet and loud tracks both move.

use std::f32::consts::TAU;

pub const BANDS: usize = 12;
/// Envelope frames per second of audio.
pub const HOP_PER_SECOND: u32 = 30;
/// FFT window length in samples (power of two).
pub const WINDOW: usize = 2048;
/// Bar level units per second while a bar falls. Rising bars jump straight to the
/// new level so attacks stay snappy.
pub const RELEASE_PER_S: f32 = 5.0;

const F_MIN: f32 = 40.0;
const F_MAX: f32 = 12_000.0;
/// Band levels below this many dB under the track peak read as silence.
const DB_FLOOR: f32 = -60.0;

/// Analysis of one rendered buffer (an intro, a loop body, or a whole song).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope {
    hop: usize,
    sr: u32,
    samples: usize,
    bands: Vec<[u8; BANDS]>,
}

impl Envelope {
    /// Playback length of the analysed buffer.
    pub fn seconds(&self) -> f32 {
        self.samples as f32 / self.sr as f32
    }

    /// True for an empty buffer (no frames).
    pub fn is_empty(&self) -> bool {
        self.bands.is_empty()
    }

    /// Compact footprint, for the loading-screen report.
    pub fn bytes(&self) -> usize {
        self.bands.len() * BANDS
    }

    /// Interpolated 0..1 band levels at `seconds` into the buffer; `None` when the
    /// buffer had no samples.
    pub fn levels_at(&self, seconds: f32) -> Option<[f32; BANDS]> {
        let last = self.bands.len().checked_sub(1)?;
        let pos = seconds.max(0.0) * self.sr as f32 / self.hop as f32;
        let i = (pos.floor() as usize).min(last);
        let frac = if i < last {
            (pos - i as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let a = &self.bands[i];
        let b = &self.bands[(i + 1).min(last)];
        let mut out = [0.0f32; BANDS];
        for (k, o) in out.iter_mut().enumerate() {
            let (x, y) = (f32::from(a[k]) / 255.0, f32::from(b[k]) / 255.0);
            *o = x + (y - x) * frac;
        }
        Some(out)
    }
}

/// Segment of the current BGM the playhead is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Segment {
    Intro,
    Body,
}

/// Position inside the track's rendered buffers at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playhead {
    pub segment: Segment,
    /// Seconds into the segment's buffer.
    pub seconds: f32,
}

/// Where the audio is at `now`. The intro plays once, then the body loops on its
/// own length; `body_len == 0` means the whole song loops, so the intro buffer
/// (which then holds the whole song) wraps on itself.
pub fn playhead(
    now: f64,
    start: f64,
    body_start: Option<f64>,
    intro_len: f32,
    body_len: f32,
) -> Playhead {
    if let Some(bs) = body_start
        && now >= bs
    {
        return Playhead {
            segment: Segment::Body,
            seconds: wrap_seconds((now - bs) as f32, body_len),
        };
    }
    let elapsed = (now - start).max(0.0) as f32;
    let seconds = if body_len <= 0.0 {
        wrap_seconds(elapsed, intro_len)
    } else {
        elapsed.min(intro_len)
    };
    Playhead {
        segment: Segment::Intro,
        seconds,
    }
}

fn wrap_seconds(t: f32, len: f32) -> f32 {
    if len <= 0.0 { 0.0 } else { t.rem_euclid(len) }
}

/// Collapses the 12 bands into `N` display bars (1..=12) by averaging each bar's
/// contiguous slice of bands. Fixed-size so the per-frame draw path stays
/// allocation-free.
pub fn bars_from_bands<const N: usize>(bands: &[f32; BANDS]) -> [f32; N] {
    std::array::from_fn(|i| {
        let lo = i * BANDS / N.max(1);
        let hi = ((i + 1) * BANDS / N.max(1)).max(lo + 1).min(BANDS);
        let slice = &bands[lo..hi];
        slice.iter().sum::<f32>() / slice.len() as f32
    })
}

/// Moves `current` toward `target` (0 for "no audio"): rises at once, falls at
/// [`RELEASE_PER_S`] so bars settle instead of flickering.
pub fn smooth_levels(current: &mut [f32; BANDS], target: Option<&[f32; BANDS]>, dt: f32) {
    for (i, cur) in current.iter_mut().enumerate() {
        let want = target.map_or(0.0, |t| t[i]).clamp(0.0, 1.0);
        *cur = if want >= *cur {
            want
        } else {
            (*cur - RELEASE_PER_S * dt.max(0.0)).max(want)
        };
    }
}

/// Analyzes a 44.1 kHz mono PCM buffer into its band envelope.
pub fn analyze(pcm: &[i16], sr: u32) -> Envelope {
    let hop = hop_samples(sr);
    let frames = pcm.len().div_ceil(hop);
    let mut envelope = Envelope {
        hop,
        sr,
        samples: pcm.len(),
        bands: vec![[0u8; BANDS]; frames],
    };
    if frames == 0 {
        return envelope;
    }
    let window: Vec<f32> = (0..WINDOW)
        .map(|i| 0.5 - 0.5 * (TAU * i as f32 / (WINDOW - 1) as f32).cos())
        .collect();
    let ranges = band_bins(sr);
    let mut fft = Fft::new(WINDOW);
    let mut energies = vec![[0f32; BANDS]; frames];
    let mut peak = 0f32;
    let mut buf = vec![0f32; WINDOW];
    for (f, row) in energies.iter_mut().enumerate() {
        let center = (f * hop + hop / 2) as isize;
        fill_window(pcm, center - WINDOW as isize / 2, &window, &mut buf);
        fft.run(&buf);
        for (band, &(lo, hi)) in row.iter_mut().zip(&ranges) {
            let power: f32 = (lo..hi).map(|k| fft.power(k)).sum();
            // Mean power per bin: bands hold very different bin counts.
            *band = (power / (hi - lo) as f32).sqrt();
            peak = peak.max(*band);
        }
    }
    if peak > 0.0 {
        for (row, out) in energies.iter().zip(&mut envelope.bands) {
            for (band, byte) in row.iter().zip(out.iter_mut()) {
                let db = 20.0 * (band / peak).max(1e-9).log10();
                *byte = (((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        }
    }
    envelope
}

fn hop_samples(sr: u32) -> usize {
    (sr / HOP_PER_SECOND).max(1) as usize
}

/// Inclusive-exclusive FFT bin range per band.
fn band_bins(sr: u32) -> [(usize, usize); BANDS] {
    let hz_per_bin = sr as f32 / WINDOW as f32;
    let ratio = F_MAX / F_MIN;
    let mut out = [(0, 0); BANDS];
    for (k, slot) in out.iter_mut().enumerate() {
        let f0 = F_MIN * ratio.powf(k as f32 / BANDS as f32);
        let f1 = F_MIN * ratio.powf((k + 1) as f32 / BANDS as f32);
        let hi = ((f1 / hz_per_bin).ceil() as usize).clamp(2, WINDOW / 2);
        let lo = ((f0 / hz_per_bin).floor() as usize).clamp(1, hi - 1);
        *slot = (lo, hi);
    }
    out
}

fn fill_window(pcm: &[i16], start: isize, window: &[f32], out: &mut [f32]) {
    for (i, (o, w)) in out.iter_mut().zip(window).enumerate() {
        let idx = start + i as isize;
        let x = if idx >= 0 && (idx as usize) < pcm.len() {
            f32::from(pcm[idx as usize]) / 32768.0
        } else {
            0.0
        };
        *o = x * w;
    }
}

/// In-place iterative radix-2 Cooley-Tukey FFT with precomputed twiddles.
struct Fft {
    n: usize,
    re: Vec<f32>,
    im: Vec<f32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
}

impl Fft {
    fn new(n: usize) -> Self {
        debug_assert!(n.is_power_of_two());
        let cos = (0..n / 2)
            .map(|k| (TAU * k as f32 / n as f32).cos())
            .collect();
        let sin = (0..n / 2)
            .map(|k| -(TAU * k as f32 / n as f32).sin())
            .collect();
        Self {
            n,
            re: vec![0.0; n],
            im: vec![0.0; n],
            cos,
            sin,
        }
    }

    fn run(&mut self, input: &[f32]) {
        let n = self.n;
        let shift = usize::BITS - n.trailing_zeros();
        for (i, &x) in input.iter().enumerate() {
            let j = i.reverse_bits() >> shift;
            self.re[j] = x;
            self.im[j] = 0.0;
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..half {
                    let tw = k * step;
                    let (c, s) = (self.cos[tw], self.sin[tw]);
                    let (a, b) = (start + k, start + k + half);
                    let tr = self.re[b] * c - self.im[b] * s;
                    let ti = self.re[b] * s + self.im[b] * c;
                    self.re[b] = self.re[a] - tr;
                    self.im[b] = self.im[a] - ti;
                    self.re[a] += tr;
                    self.im[a] += ti;
                }
            }
            len *= 2;
        }
    }

    fn power(&self, k: usize) -> f32 {
        self.re[k] * self.re[k] + self.im[k] * self.im[k]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 44100;

    fn sine(freq: f32, amp: f32, secs: f32) -> Vec<i16> {
        let n = (SR as f32 * secs) as usize;
        (0..n)
            .map(|i| {
                let x = (TAU * freq * i as f32 / SR as f32).sin() * amp;
                (x * f32::from(i16::MAX)) as i16
            })
            .collect()
    }

    fn peak_band(levels: &[f32; BANDS]) -> usize {
        (0..BANDS)
            .max_by(|&a, &b| levels[a].total_cmp(&levels[b]))
            .unwrap()
    }

    #[test]
    fn silence_analyses_to_all_zero() {
        let env = analyze(&vec![0i16; SR as usize], SR);
        assert!(!env.is_empty());
        for &b in &env.bands {
            assert_eq!(b, [0u8; BANDS]);
        }
    }

    #[test]
    fn empty_buffer_has_no_levels() {
        let env = analyze(&[], SR);
        assert!(env.is_empty());
        assert_eq!(env.seconds(), 0.0);
        assert!(env.levels_at(0.0).is_none());
    }

    #[test]
    fn low_sine_lights_a_low_band_only() {
        let env = analyze(&sine(100.0, 0.5, 1.0), SR);
        let levels = env.levels_at(0.5).unwrap();
        let band = peak_band(&levels);
        assert!(band <= 4, "100 Hz peaked in band {band}: {levels:?}");
        assert!(levels[band] > 0.8);
        assert_eq!(levels[BANDS - 1], 0.0, "{levels:?}");
    }

    #[test]
    fn high_sine_lights_a_high_band_only() {
        let env = analyze(&sine(5000.0, 0.5, 1.0), SR);
        let levels = env.levels_at(0.5).unwrap();
        let band = peak_band(&levels);
        assert!(band >= 8, "5 kHz peaked in band {band}: {levels:?}");
        assert!(levels[band] > 0.8);
        assert!(levels[0] < 0.1 && levels[1] < 0.1, "{levels:?}");
    }

    #[test]
    fn louder_passages_read_higher() {
        let mut pcm = sine(100.0, 0.05, 0.6);
        pcm.extend(sine(100.0, 0.5, 0.6));
        let env = analyze(&pcm, SR);
        let band = peak_band(&env.levels_at(0.1).unwrap());
        let quiet = env.bands[2][band];
        let loud = env.bands[env.bands.len() - 2][band];
        assert!(quiet < loud, "quiet {quiet} vs loud {loud}");
        assert!(loud > 250);
    }

    #[test]
    fn levels_clamp_to_the_last_frame() {
        let env = analyze(&sine(440.0, 0.5, 0.2), SR);
        let a = env.levels_at(1000.0).unwrap();
        let last = env.levels_at(env.seconds()).unwrap();
        assert_eq!(a, last);
    }

    #[test]
    fn playhead_moves_from_intro_into_the_looping_body() {
        let intro = playhead(10.5, 10.0, Some(12.0), 2.0, 8.0);
        assert_eq!(intro.segment, Segment::Intro);
        assert!((intro.seconds - 0.5).abs() < 1e-6);

        let late = playhead(11.9, 10.0, Some(12.0), 2.0, 8.0);
        assert_eq!(late.segment, Segment::Intro);
        assert!((late.seconds - 1.9).abs() < 1e-6);

        let body = playhead(19.0, 10.0, Some(12.0), 2.0, 8.0);
        assert_eq!(body.segment, Segment::Body);
        assert!((body.seconds - 7.0).abs() < 1e-6);

        let wrapped = playhead(20.5, 10.0, Some(12.0), 2.0, 8.0);
        assert_eq!(wrapped.segment, Segment::Body);
        assert!((wrapped.seconds - 0.5).abs() < 1e-6);
    }

    #[test]
    fn whole_song_loop_wraps_on_its_own_length() {
        let p = playhead(19.0, 10.0, None, 4.0, 0.0);
        assert_eq!(p.segment, Segment::Intro);
        assert!((p.seconds - 1.0).abs() < 1e-6);
    }

    #[test]
    fn bands_average_into_fewer_bars() {
        let mut bands = [0.0f32; BANDS];
        bands[0..3].fill(0.6);
        bands[3..6].fill(1.0);
        bands[6..9].fill(0.0);
        bands[9..12].fill(0.3);
        let bars: [f32; 4] = bars_from_bands(&bands);
        for (got, want) in bars.iter().zip([0.6, 1.0, 0.0, 0.3]) {
            assert!((got - want).abs() < 1e-6, "{bars:?}");
        }
        assert_eq!(bars_from_bands::<BANDS>(&bands), bands);
        let single: [f32; 1] = bars_from_bands(&bands);
        let mean = 0.6 * 3.0 / 12.0 + 1.0 * 3.0 / 12.0 + 0.3 * 3.0 / 12.0;
        assert!((single[0] - mean).abs() < 1e-6, "{single:?}");
        let widened: [f32; 16] = bars_from_bands(&bands);
        assert!(widened.iter().all(|&x| (0.0..=1.0).contains(&x)));
    }

    #[test]
    fn smoothing_attacks_at_once_and_releases_slowly() {
        let mut levels = [0.0f32; BANDS];
        let loud = [1.0f32; BANDS];
        smooth_levels(&mut levels, Some(&loud), 0.016);
        assert_eq!(levels, loud);

        smooth_levels(&mut levels, None, 0.1);
        for l in levels {
            assert!((l - (1.0 - RELEASE_PER_S * 0.1)).abs() < 1e-6);
        }

        let mut levels = [0.9f32; BANDS];
        let mut target = [0.0f32; BANDS];
        target[0] = 0.2;
        let target = target;
        smooth_levels(&mut levels, Some(&target), 1.0);
        assert!(
            (levels[0] - 0.2).abs() < 1e-6,
            "release floors at the target"
        );
        assert_eq!(levels[1], 0.0);
    }
}
