//! Audio playback on macroquad. All synthesis lives in the pure submodules;
//! samples are wrapped in an in-memory WAV and handed to macroquad. Any load
//! failure is logged once and the system goes silent instead of panicking.

pub mod midi;
pub mod recorded;
pub mod sfx;
pub mod songs;
pub mod spectrum;
pub mod synth;
pub mod wav;

use std::collections::HashMap;
use std::sync::OnceLock;
use std::time::Duration;

use macroquad::audio::{PlaySoundParams, Sound};

use crate::content::tracks;

static MASTER_OVERRIDE: OnceLock<f32> = OnceLock::new();

/// Pins the master volume for this process (`--volume`), above the saved setting.
/// Not persisted, so a muted test run never changes the player's save.
pub fn override_master_volume(volume: f32) {
    let _ = MASTER_OVERRIDE.set(volume.clamp(0.0, 1.0));
}

fn master_or_override(master: f32) -> f32 {
    MASTER_OVERRIDE.get().copied().unwrap_or(master)
}

pub use sfx::Sfx;

/// One uploaded BGM. Songs with a loop region have their one-shot intro and
/// seamless body as separate buffers; the intro plays once, then the body loops.
struct Bgm {
    /// Whole song when there is no intro, else the intro buffer.
    intro: Sound,
    /// The looping part, when the song has a loop region.
    body: Option<Sound>,
    /// Musical length of the intro; the body starts here. Shorter than the
    /// intro buffer when its release tail rings into the body.
    intro_len: Duration,
    /// Band envelopes of the buffers above, for the music visualizers.
    spectrum: BgmSpectrum,
}

/// Analysis of both halves of a [`Bgm`], taken from the same samples that were
/// uploaded so the visualizer and the speakers agree.
#[derive(Default)]
struct BgmSpectrum {
    intro: Option<spectrum::Envelope>,
    body: Option<spectrum::Envelope>,
}

pub struct AudioSystem {
    enabled: bool,
    warned: bool,
    sfx: HashMap<Sfx, Sound>,
    bgms: HashMap<String, Bgm>,
    current: Option<String>,
    /// Whether `current` is actually playing on the device.
    bgm_playing: bool,
    /// While the intro of `current` plays: `get_time()` at which the body starts.
    /// macroquad's clock rather than `std::time::Instant`, which panics on wasm32.
    intro_deadline: Option<f64>,
    /// `get_time()` at which `current` started, and when its body did.
    bgm_start: Option<f64>,
    body_start: Option<f64>,
    master: f32,
    bgm_vol: f32,
    sfx_vol: f32,
}

/// Progress for the loading screen: `total` is the number of MIDI-backed BGM
/// slots (bundled + custom), `done` how many finished. Built-in
/// synth songs are rendered too but are not counted here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoadProgress {
    pub done: usize,
    pub total: usize,
}

impl AudioSystem {
    /// Pre-renders every SFX, every built-in BGM (using a registry slot
    /// override when one exists) and every bundled/custom MIDI track, then
    /// uploads them to macroquad.
    pub async fn load() -> AudioSystem {
        Self::load_with(|_| {}).await
    }

    /// Like [`AudioSystem::load`], calling `on_progress` after each MIDI-backed
    /// track so the caller can redraw the loading screen. Never called when
    /// there is no MIDI. The caller yields frames.
    pub async fn load_with(mut on_progress: impl FnMut(LoadProgress)) -> AudioSystem {
        let mut sys = Self::disabled();
        sys.enabled = true;
        for &s in sfx::ALL {
            let pcm = sfx::render_sfx(s, synth::SAMPLE_RATE);
            match sys.upload(&pcm).await {
                Some(sound) => {
                    sys.sfx.insert(s, sound);
                }
                None => return sys,
            }
        }
        let ids: Vec<&'static str> = crate::content::tracks::all_bgms()
            .iter()
            .map(|b| b.id)
            .collect();
        // DESIGN §14.6 counts the bundled/recorded tracks; built-in synth songs
        // are not part of the "Rendering BGM tracks... n/total" line.
        let total = ids
            .iter()
            .filter(|id| tracks::song(id).is_some() || tracks::recorded(id).is_some())
            .count();
        let mut done = 0usize;
        if total > 0 {
            on_progress(LoadProgress { done, total });
            macroquad::window::next_frame().await;
        }
        for id in ids {
            let is_bundled = tracks::song(id).is_some() || tracks::recorded(id).is_some();
            let bgm = if let Some(recorded) = tracks::recorded(id) {
                match sys.upload_recorded(recorded).await {
                    Some(bgm) => bgm,
                    None => return sys,
                }
            } else {
                let song = tracks::song(id)
                    .cloned()
                    .or_else(|| songs::song(id))
                    .unwrap_or_else(empty_song);
                match sys.upload_song(&song).await {
                    Some(bgm) => bgm,
                    None => return sys,
                }
            };
            sys.bgms.insert(id.to_owned(), bgm);
            if is_bundled {
                done += 1;
                on_progress(LoadProgress { done, total });
                macroquad::window::next_frame().await;
            }
        }
        sys
    }

    /// A system that never makes a sound and never calls into macroquad.
    pub fn disabled() -> AudioSystem {
        AudioSystem {
            enabled: false,
            warned: false,
            sfx: HashMap::new(),
            bgms: HashMap::new(),
            current: None,
            bgm_playing: false,
            intro_deadline: None,
            bgm_start: None,
            body_start: None,
            master: master_or_override(1.0),
            bgm_vol: 1.0,
            sfx_vol: 1.0,
        }
    }

    async fn upload(&mut self, pcm: &[i16]) -> Option<Sound> {
        if !self.enabled {
            return None;
        }
        let bytes = wav::encode_wav(pcm, synth::SAMPLE_RATE);
        match macroquad::audio::load_sound_from_bytes(&bytes).await {
            Ok(sound) => Some(sound),
            Err(e) => {
                self.fail(&format!("could not load sound ({e:?})"));
                None
            }
        }
    }

    /// Renders, analyzes and uploads a song, splitting it at the loop point when
    /// it has an intro. The two buffers share the sample at the join, so the
    /// handoff is as gapless as the loop wrap itself.
    async fn upload_song(&mut self, song: &synth::Song) -> Option<Bgm> {
        if song.intro_steps() == 0 {
            let pcm = synth::render_song(song, synth::SAMPLE_RATE);
            let intro = self.upload(&pcm).await?;
            return Some(Bgm {
                intro,
                body: None,
                intro_len: Duration::ZERO,
                spectrum: BgmSpectrum {
                    intro: Some(spectrum::analyze(&pcm, synth::SAMPLE_RATE)),
                    body: None,
                },
            });
        }
        let intro_pcm = synth::render_intro(song, synth::SAMPLE_RATE);
        let body_pcm = synth::render_loop(song, synth::SAMPLE_RATE);
        let body = self.upload(&body_pcm).await?;
        let intro = self.upload(&intro_pcm).await?;
        Some(Bgm {
            intro,
            body: Some(body),
            intro_len: samples_duration(song.intro_len(synth::SAMPLE_RATE)),
            spectrum: BgmSpectrum {
                intro: Some(spectrum::analyze(&intro_pcm, synth::SAMPLE_RATE)),
                body: Some(spectrum::analyze(&body_pcm, synth::SAMPLE_RATE)),
            },
        })
    }

    /// Uploads a decoded recorded track, splitting it at its loop point the
    /// same way [`AudioSystem::upload_song`] splits a marked synth song.
    async fn upload_recorded(&mut self, recorded: &recorded::Recorded) -> Option<Bgm> {
        let intro_pcm = recorded.intro();
        let body_pcm = recorded.body();
        let envelope = |pcm: &[i16]| spectrum::analyze(pcm, synth::SAMPLE_RATE);
        let intro_spectrum = envelope(&intro_pcm);
        let body_spectrum = body_pcm.as_deref().map(envelope);
        let intro = self.upload(&intro_pcm).await?;
        let body = match &body_pcm {
            Some(pcm) => Some(self.upload(pcm).await?),
            None => None,
        };
        Some(Bgm {
            intro,
            body,
            intro_len: samples_duration(intro_pcm.len()),
            spectrum: BgmSpectrum {
                intro: Some(intro_spectrum),
                body: body_spectrum,
            },
        })
    }

    fn fail(&mut self, what: &str) {
        if !self.warned {
            eprintln!("audio: {what}; continuing without sound");
            self.warned = true;
        }
        self.enabled = false;
    }

    /// Registers (or replaces) a whole-song BGM from raw 44.1 kHz mono samples,
    /// e.g. a rendered custom MIDI file. Restarts it if it is the current track.
    pub async fn add_bgm_samples(&mut self, id: String, samples: Vec<i16>) {
        let Some(sound) = self.upload(&samples).await else {
            return;
        };
        let envelope = spectrum::analyze(&samples, synth::SAMPLE_RATE);
        self.replace_bgm(
            id,
            Bgm {
                intro: sound,
                body: None,
                intro_len: Duration::ZERO,
                spectrum: BgmSpectrum {
                    intro: Some(envelope),
                    body: None,
                },
            },
        );
    }

    /// Like [`AudioSystem::add_bgm_samples`] for an imported song, keeping the
    /// intro/loop split.
    pub async fn add_bgm_song(&mut self, id: String, song: &synth::Song) {
        let Some(bgm) = self.upload_song(song).await else {
            return;
        };
        self.replace_bgm(id, bgm);
    }

    fn replace_bgm(&mut self, id: String, bgm: Bgm) {
        let was_current = self.current.as_deref() == Some(id.as_str());
        if was_current {
            self.stop_bgm();
        }
        if let Some(old) = self.bgms.insert(id.clone(), bgm) {
            macroquad::audio::stop_sound(&old.intro);
            if let Some(body) = &old.body {
                macroquad::audio::stop_sound(body);
            }
        }
        if was_current {
            self.play_bgm(&id);
        }
    }

    pub fn has_bgm(&self, id: &str) -> bool {
        self.bgms.contains_key(id)
    }

    fn sfx_volume(&self) -> f32 {
        (self.master * self.sfx_vol).clamp(0.0, 1.0)
    }

    fn bgm_volume(&self) -> f32 {
        (self.master * self.bgm_vol).clamp(0.0, 1.0)
    }
}

impl AudioSystem {
    pub fn play_sfx(&mut self, s: Sfx) {
        let volume = self.sfx_volume();
        if !self.enabled || volume <= 0.0 {
            return;
        }
        if let Some(sound) = self.sfx.get(&s) {
            let params = PlaySoundParams {
                looped: false,
                volume,
            };
            macroquad::audio::play_sound(sound, params);
        }
    }

    /// Plays `id`, stopping the previous track. No-op if `id` is already
    /// current. Songs with a loop region play their intro once and then loop
    /// the body; the rest loop whole through the device's own looping.
    pub fn play_bgm(&mut self, id: &str) {
        if self.current.as_deref() == Some(id) {
            return;
        }
        self.stop_bgm();
        self.current = Some(id.to_owned());
        if !self.enabled {
            return;
        }
        let Some(bgm) = self.bgms.get(id) else {
            return;
        };
        let volume = self.bgm_volume();
        macroquad::audio::play_sound(
            &bgm.intro,
            PlaySoundParams {
                looped: bgm.body.is_none(),
                volume,
            },
        );
        // A marked song's body starts when the intro's musical length is up;
        // the intro's release tail can ring a little into it.
        let now = macroquad::time::get_time();
        self.intro_deadline = bgm.body.as_ref().map(|_| now + bgm.intro_len.as_secs_f64());
        self.bgm_start = Some(now);
        self.body_start = None;
        self.bgm_playing = true;
    }

    pub fn stop_bgm(&mut self) {
        if let Some(bgm) = self.playing_bgm() {
            macroquad::audio::stop_sound(&bgm.intro);
            if let Some(body) = &bgm.body {
                macroquad::audio::stop_sound(body);
            }
        }
        self.current = None;
        self.bgm_playing = false;
        self.intro_deadline = None;
        self.bgm_start = None;
        self.body_start = None;
    }

    fn playing_bgm(&self) -> Option<&Bgm> {
        if !self.enabled || !self.bgm_playing {
            return None;
        }
        self.bgms.get(self.current.as_deref()?)
    }

    pub fn current_bgm(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// The current BGM's band levels (0..1, low to high) at the playhead right
    /// now; `None` when no BGM is audible, so visualizers can sit still.
    pub fn spectrum(&self) -> Option<[f32; spectrum::BANDS]> {
        if !self.enabled || !self.bgm_playing || self.bgm_volume() <= 0.0 {
            return None;
        }
        let bgm = self.bgms.get(self.current.as_deref()?)?;
        let intro = bgm.spectrum.intro.as_ref()?;
        let intro_len = if bgm.spectrum.body.is_some() {
            bgm.intro_len.as_secs_f32()
        } else {
            intro.seconds()
        };
        let body_len = bgm.spectrum.body.as_ref().map_or(0.0, |b| b.seconds());
        let at = spectrum::playhead(
            macroquad::time::get_time(),
            self.bgm_start?,
            self.body_start,
            intro_len,
            body_len,
        );
        let envelope = match at.segment {
            spectrum::Segment::Body => bgm.spectrum.body.as_ref().unwrap_or(intro),
            spectrum::Segment::Intro => intro,
        };
        envelope.levels_at(at.seconds)
    }

    /// Volumes in 0..=1; the BGM volume is applied live to the current track.
    pub fn set_volumes(&mut self, master: f32, bgm: f32, sfx: f32) {
        self.master = master_or_override(master.clamp(0.0, 1.0));
        self.bgm_vol = bgm.clamp(0.0, 1.0);
        self.sfx_vol = sfx.clamp(0.0, 1.0);
        if let Some(bgm) = self.playing_bgm() {
            let volume = self.bgm_volume();
            macroquad::audio::set_sound_volume(&bgm.intro, volume);
            if let Some(body) = &bgm.body {
                macroquad::audio::set_sound_volume(body, volume);
            }
        }
    }

    /// Per-frame hook: starts the loop body when the intro's time is up. The
    /// intro keeps ringing (release tail) and is stopped once it has ended.
    pub fn update(&mut self) {
        let Some(deadline) = self.intro_deadline else {
            return;
        };
        if macroquad::time::get_time() < deadline {
            return;
        }
        self.intro_deadline = None;
        let Some(body) = self.playing_bgm().and_then(|b| b.body.clone()) else {
            return;
        };
        self.body_start = Some(macroquad::time::get_time());
        macroquad::audio::play_sound(
            &body,
            PlaySoundParams {
                looped: true,
                volume: self.bgm_volume(),
            },
        );
    }
}

fn samples_duration(samples: usize) -> Duration {
    Duration::from_secs_f64(samples as f64 / f64::from(synth::SAMPLE_RATE))
}

fn empty_song() -> synth::Song {
    synth::Song {
        bpm: 120.0,
        steps_per_bar: 16,
        bars: 1,
        loop_start: 0,
        loop_end: 0,
        channels: Vec::new(),
    }
}

/// Renders every song and SFX without touching macroquad; returns the total sample
/// count. Used by `--smoke` to exercise the synth headlessly.
pub fn render_all_for_smoke() -> usize {
    render_and_analyze_for_smoke().0
}

/// Like [`render_all_for_smoke`], also building each track's band envelopes the
/// way the loading screen does, and returning how many envelope bytes that cost.
pub fn render_and_analyze_for_smoke() -> (usize, usize) {
    let mut music: usize = 0;
    let mut analyzed = 0usize;
    let mut take = |song: &synth::Song| {
        let intro = synth::render_intro(song, synth::SAMPLE_RATE);
        let body = synth::render_loop(song, synth::SAMPLE_RATE);
        if song.intro_steps() > 0 {
            music += intro.len() + body.len();
            analyzed += spectrum::analyze(&intro, synth::SAMPLE_RATE).bytes();
            analyzed += spectrum::analyze(&body, synth::SAMPLE_RATE).bytes();
        } else {
            music += body.len();
            analyzed += spectrum::analyze(&body, synth::SAMPLE_RATE).bytes();
        }
    };
    for id in songs::IDS {
        if let Some(song) = tracks::song(id).cloned().or_else(|| songs::song(id)) {
            take(&song);
        }
    }
    if let Some(reg) = tracks::registry() {
        for b in reg
            .all_bgms()
            .into_iter()
            .filter(|b| !songs::IDS.contains(&b.id))
        {
            if let Some(song) = tracks::song(b.id) {
                take(song);
            }
        }
    }
    if let Some(reg) = tracks::registry() {
        for b in reg.all_bgms() {
            let Some(recorded) = tracks::recorded(b.id) else {
                continue;
            };
            let intro = recorded.intro();
            let body = recorded.body();
            music += intro.len() + body.as_ref().map_or(0, Vec::len);
            analyzed += spectrum::analyze(&intro, synth::SAMPLE_RATE).bytes();
            if let Some(body) = &body {
                analyzed += spectrum::analyze(body, synth::SAMPLE_RATE).bytes();
            }
        }
    }
    let effects: usize = sfx::ALL
        .iter()
        .map(|&s| sfx::render_sfx(s, synth::SAMPLE_RATE).len())
        .sum();
    (music + effects, analyzed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_everything_and_report_time() {
        let t = std::time::Instant::now();
        let samples = render_all_for_smoke();
        let elapsed = t.elapsed();
        for id in songs::IDS {
            let s = songs::song(id).unwrap();
            println!("{id}: {:.2} s loop", s.loop_seconds());
        }
        println!(
            "rendered {samples} samples ({:.1} s of audio) in {elapsed:?}",
            samples as f64 / f64::from(synth::SAMPLE_RATE)
        );
        assert!(samples > 0);
    }

    #[test]
    fn spectrum_analysis_cost_and_footprint() {
        let songs: Vec<synth::Song> = songs::IDS.iter().filter_map(|id| songs::song(id)).collect();
        let buffers: Vec<Vec<i16>> = songs
            .iter()
            .map(|s| synth::render_song(s, synth::SAMPLE_RATE))
            .collect();
        let t = std::time::Instant::now();
        let mut bytes = 0;
        let mut seconds = 0.0f64;
        for pcm in &buffers {
            bytes += spectrum::analyze(pcm, synth::SAMPLE_RATE).bytes();
            seconds += pcm.len() as f64 / f64::from(synth::SAMPLE_RATE);
        }
        let elapsed = t.elapsed();
        println!(
            "spectrum: analysed {seconds:.0} s of BGM in {elapsed:?} \
             ({:.2} s per minute, {bytes} bytes, {:.1} KB per minute)",
            elapsed.as_secs_f64() / (seconds / 60.0).max(1e-9),
            bytes as f64 / (seconds / 60.0).max(1e-9) / 1024.0,
        );
        let per_minute = bytes as f64 / (seconds / 60.0).max(1e-9);
        assert!((20_000.0..22_000.0).contains(&per_minute), "{per_minute}");
        let _ = render_and_analyze_for_smoke();
    }

    #[test]
    fn disabled_system_is_silent_and_tracks_bgm() {
        let mut a = AudioSystem::disabled();
        a.play_sfx(Sfx::Jump);
        a.play_bgm("sketchbook_debut");
        assert_eq!(a.current_bgm(), Some("sketchbook_debut"));
        a.set_volumes(0.5, 2.0, -1.0);
        a.update();
        a.stop_bgm();
        assert_eq!(a.current_bgm(), None);
    }

    #[test]
    fn looped_song_splits_into_intro_and_body() {
        let song = synth::Song {
            bpm: 120.0,
            steps_per_bar: 16,
            bars: 2,
            loop_start: 16,
            loop_end: 0,
            channels: Vec::new(),
        };
        assert_eq!(
            synth::render_intro(&song, synth::SAMPLE_RATE).len(),
            song.intro_len(synth::SAMPLE_RATE)
        );
        assert_eq!(
            synth::render_loop(&song, synth::SAMPLE_RATE).len(),
            song.body_len(synth::SAMPLE_RATE)
        );
        assert_eq!(
            synth::render_song(&song, synth::SAMPLE_RATE).len(),
            song.pass_len(synth::SAMPLE_RATE)
        );
        assert_eq!(
            samples_duration(song.intro_len(synth::SAMPLE_RATE)),
            Duration::from_secs(2)
        );
    }
}
