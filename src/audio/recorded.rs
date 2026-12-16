//! Recorded BGMs. `build.rs` runs ffmpeg over every non-MIDI source in
//! `assets/bgm/` and embeds the result as mono 44.1 kHz Ogg Vorbis; this module
//! turns those bytes into the same PCM buffers the synth path uploads, so
//! playback, looping, the spectrum visualizer and the Jukebox behave alike.
//!
//! `lewton` is pure Rust (no C deps), so Android and the wasm32 port decode it
//! with the same code.

use std::io::Cursor;

use lewton::inside_ogg::OggStreamReader;

use super::synth::SAMPLE_RATE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Vorbis,
    SampleRate(u32),
    NoSamples,
}

impl DecodeError {
    pub fn user_message(&self) -> &'static str {
        match self {
            DecodeError::Vorbis => "Could not read this file",
            DecodeError::SampleRate(_) => "Unsupported sample rate",
            DecodeError::NoSamples => "No audio found",
        }
    }
}

/// Decodes a Vorbis stream to mono samples at [`SAMPLE_RATE`]. The build always
/// transcodes to that rate and channel count, so a mismatch means a stale or
/// hand-made file rather than something to resample here.
pub fn decode(bytes: &[u8]) -> Result<Vec<i16>, DecodeError> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes)).map_err(|_| DecodeError::Vorbis)?;
    let rate = reader.ident_hdr.audio_sample_rate;
    if rate != SAMPLE_RATE {
        return Err(DecodeError::SampleRate(rate));
    }
    let channels = usize::from(reader.ident_hdr.audio_channels).max(1);
    let mut pcm = Vec::new();
    loop {
        let packet = reader
            .read_dec_packet_itl()
            .map_err(|_| DecodeError::Vorbis)?;
        let Some(packet) = packet else { break };
        for frame in packet.chunks_exact(channels) {
            let sum: i32 = frame.iter().map(|&s| i32::from(s)).sum();
            pcm.push((sum / channels as i32) as i16);
        }
    }
    if pcm.is_empty() {
        return Err(DecodeError::NoSamples);
    }
    Ok(pcm)
}

/// A decoded recorded track plus its sidecar loop region and gain.
///
/// `loop_start`/`loop_end` are in samples and already clamped to the file;
/// `loop_start == 0` means the whole file loops, exactly like a synth song
/// without markers.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorded {
    pcm: Vec<i16>,
    sr: u32,
    loop_start: usize,
    loop_end: usize,
    volume: f32,
}

impl Recorded {
    /// Builds the track, clamping the loop region (in seconds) to the file and
    /// the gain to `0..=2`. A region that is empty, inverted or starts past the
    /// end collapses to the whole file.
    pub fn new(
        pcm: Vec<i16>,
        sr: u32,
        loop_start: Option<f32>,
        loop_end: Option<f32>,
        volume: Option<f32>,
    ) -> Self {
        let len = pcm.len();
        let at = |seconds: f32| ((seconds.max(0.0) * sr as f32).round() as usize).min(len);
        let start = loop_start.map(at).unwrap_or(0);
        let end = loop_end.map(at).unwrap_or(len);
        let (loop_start, loop_end) = if start < end { (start, end) } else { (0, len) };
        Self {
            pcm,
            sr,
            loop_start,
            loop_end,
            volume: volume.unwrap_or(1.0).clamp(0.0, 2.0),
        }
    }

    /// Whole-file length in seconds, used for the bundled audio budget.
    pub fn seconds(&self) -> f32 {
        self.pcm.len() as f32 / self.sr as f32
    }

    /// Loop body start in samples (0 = no intro).
    pub fn loop_start_samples(&self) -> usize {
        self.loop_start
    }

    /// Loop body end in samples.
    pub fn loop_end_samples(&self) -> usize {
        self.loop_end
    }

    /// Whether the track plays an intro once before looping its body.
    pub fn has_intro(&self) -> bool {
        self.loop_start > 0
    }

    /// The buffer played once: everything before the loop body (or up to
    /// `loop_end` when the loop starts at the beginning).
    pub fn intro(&self) -> Vec<i16> {
        let end = if self.has_intro() {
            self.loop_start
        } else {
            self.loop_end
        };
        self.scaled(&self.pcm[..end])
    }

    /// The looping body, when an intro precedes it.
    pub fn body(&self) -> Option<Vec<i16>> {
        self.has_intro()
            .then(|| self.scaled(&self.pcm[self.loop_start..self.loop_end]))
    }

    fn scaled(&self, samples: &[i16]) -> Vec<i16> {
        if (self.volume - 1.0).abs() < f32::EPSILON {
            return samples.to_vec();
        }
        samples
            .iter()
            .map(|&s| (f32::from(s) * self.volume).clamp(-32768.0, 32767.0) as i16)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ramp(len: usize) -> Vec<i16> {
        (0..len).map(|i| (i % 1000) as i16).collect()
    }

    #[test]
    fn whole_file_loops_without_markers() {
        let rec = Recorded::new(
            ramp(SAMPLE_RATE as usize * 4),
            SAMPLE_RATE,
            None,
            None,
            None,
        );
        assert!(!rec.has_intro());
        assert_eq!(rec.intro().len(), SAMPLE_RATE as usize * 4);
        assert!(rec.body().is_none());
        assert!((rec.seconds() - 4.0).abs() < 0.01);
    }

    #[test]
    fn loop_points_split_intro_and_body() {
        let rec = Recorded::new(
            ramp(SAMPLE_RATE as usize * 10),
            SAMPLE_RATE,
            Some(2.0),
            Some(6.0),
            None,
        );
        assert!(rec.has_intro());
        assert_eq!(rec.loop_start_samples(), SAMPLE_RATE as usize * 2);
        assert_eq!(rec.loop_end_samples(), SAMPLE_RATE as usize * 6);
        assert_eq!(rec.intro().len(), SAMPLE_RATE as usize * 2);
        assert_eq!(rec.body().unwrap().len(), SAMPLE_RATE as usize * 4);
    }

    #[test]
    fn loop_points_clamp_to_the_track_length() {
        let rec = Recorded::new(
            ramp(SAMPLE_RATE as usize * 5),
            SAMPLE_RATE,
            Some(-3.0),
            Some(600.0),
            None,
        );
        assert_eq!(rec.loop_start_samples(), 0);
        assert_eq!(rec.loop_end_samples(), SAMPLE_RATE as usize * 5);
        assert_eq!(rec.intro().len(), SAMPLE_RATE as usize * 5);
        assert!(rec.body().is_none());

        let past_end = Recorded::new(
            ramp(SAMPLE_RATE as usize * 5),
            SAMPLE_RATE,
            Some(90.0),
            Some(120.0),
            None,
        );
        assert!(!past_end.has_intro());
        assert_eq!(past_end.loop_end_samples(), SAMPLE_RATE as usize * 5);

        let inverted = Recorded::new(
            ramp(SAMPLE_RATE as usize * 5),
            SAMPLE_RATE,
            Some(4.0),
            Some(2.0),
            None,
        );
        assert!(!inverted.has_intro());
        assert_eq!(inverted.intro().len(), SAMPLE_RATE as usize * 5);
    }

    #[test]
    fn volume_scales_the_uploaded_samples_and_clamps_to_two() {
        let pcm = vec![1000, -1000, 20000, -20000];
        let quiet = Recorded::new(pcm.clone(), SAMPLE_RATE, None, None, Some(0.5));
        assert_eq!(quiet.intro(), vec![500, -500, 10000, -10000]);
        let loud = Recorded::new(pcm.clone(), SAMPLE_RATE, None, None, Some(9.0));
        assert_eq!(loud.intro(), vec![2000, -2000, 32767, -32768]);
        let default = Recorded::new(pcm, SAMPLE_RATE, None, None, None);
        assert_eq!(default.intro(), vec![1000, -1000, 20000, -20000]);
    }
}
