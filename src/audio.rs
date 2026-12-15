//! Audio playback on macroquad. All synthesis lives in the pure submodules;
//! samples are wrapped in an in-memory WAV and handed to macroquad. Any load
//! failure is logged once and the system goes silent instead of panicking.

pub mod midi;
pub mod sfx;
pub mod songs;
pub mod synth;
pub mod wav;

use std::collections::HashMap;

use macroquad::audio::{PlaySoundParams, Sound};

use crate::content::tracks;

pub use sfx::Sfx;

pub struct AudioSystem {
    enabled: bool,
    warned: bool,
    sfx: HashMap<Sfx, Sound>,
    bgms: HashMap<String, Sound>,
    current: Option<String>,
    /// Whether `current` is actually looping on the device.
    bgm_playing: bool,
    master: f32,
    bgm_vol: f32,
    sfx_vol: f32,
}

/// Progress for the loading screen: `total` is the number of MIDI-backed BGM
/// slots (overrides + bundled + custom), `done` how many finished. Built-in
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
        // DESIGN §14.6 counts MIDI tracks only; built-in synth songs are not
        // part of the "Rendering MIDI tracks... n/total" line.
        let total = ids.iter().filter(|id| tracks::song(id).is_some()).count();
        let mut done = 0usize;
        if total > 0 {
            on_progress(LoadProgress { done, total });
            macroquad::window::next_frame().await;
        }
        for id in ids {
            let is_midi = tracks::song(id).is_some();
            let pcm = tracks::song(id)
                .cloned()
                .or_else(|| songs::song(id))
                .map(|s| synth::render_song(&s, synth::SAMPLE_RATE))
                .unwrap_or_default();
            match sys.upload(&pcm).await {
                Some(sound) => {
                    sys.bgms.insert(id.to_owned(), sound);
                }
                None => return sys,
            }
            if is_midi {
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
            master: 1.0,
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

    fn fail(&mut self, what: &str) {
        if !self.warned {
            eprintln!("audio: {what}; continuing without sound");
            self.warned = true;
        }
        self.enabled = false;
    }

    /// Registers (or replaces) a BGM from raw 44.1 kHz mono samples, e.g. a
    /// rendered custom MIDI file. Restarts it if it is the current track.
    pub async fn add_bgm_samples(&mut self, id: String, samples: Vec<i16>) {
        let Some(sound) = self.upload(&samples).await else {
            return;
        };
        let was_current = self.current.as_deref() == Some(id.as_str());
        if was_current {
            self.stop_bgm();
        }
        if let Some(old) = self.bgms.insert(id.clone(), sound) {
            macroquad::audio::stop_sound(&old);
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

    /// Loops `id`, stopping the previous track. No-op if `id` is already current.
    pub fn play_bgm(&mut self, id: &str) {
        if self.current.as_deref() == Some(id) {
            return;
        }
        self.stop_bgm();
        self.current = Some(id.to_owned());
        if !self.enabled {
            return;
        }
        if let Some(sound) = self.bgms.get(id) {
            let params = PlaySoundParams {
                looped: true,
                volume: self.bgm_volume(),
            };
            macroquad::audio::play_sound(sound, params);
            self.bgm_playing = true;
        }
    }

    pub fn stop_bgm(&mut self) {
        if let Some(sound) = self.playing_bgm() {
            macroquad::audio::stop_sound(sound);
        }
        self.current = None;
        self.bgm_playing = false;
    }

    fn playing_bgm(&self) -> Option<&Sound> {
        if !self.enabled || !self.bgm_playing {
            return None;
        }
        self.bgms.get(self.current.as_deref()?)
    }

    pub fn current_bgm(&self) -> Option<&str> {
        self.current.as_deref()
    }

    /// Volumes in 0..=1; the BGM volume is applied live to the current track.
    pub fn set_volumes(&mut self, master: f32, bgm: f32, sfx: f32) {
        self.master = master.clamp(0.0, 1.0);
        self.bgm_vol = bgm.clamp(0.0, 1.0);
        self.sfx_vol = sfx.clamp(0.0, 1.0);
        if let Some(sound) = self.playing_bgm() {
            macroquad::audio::set_sound_volume(sound, self.bgm_volume());
        }
    }

    /// Per-frame hook; macroquad mixes on its own thread, so nothing to do yet.
    pub fn update(&mut self) {}
}

/// Renders every song and SFX without touching macroquad; returns the total sample
/// count. Used by `--smoke` to exercise the synth headlessly.
pub fn render_all_for_smoke() -> usize {
    let mut music: usize = songs::IDS
        .iter()
        .filter_map(|id| {
            tracks::song(id)
                .cloned()
                .or_else(|| songs::song(id))
                .map(|s| synth::render_song(&s, synth::SAMPLE_RATE).len())
        })
        .sum();
    if let Some(reg) = tracks::registry() {
        music += reg
            .all_bgms()
            .into_iter()
            .filter(|b| !songs::IDS.contains(&b.id))
            .map(|b| {
                tracks::song(b.id).map_or(0, |s| synth::render_song(s, synth::SAMPLE_RATE).len())
            })
            .sum::<usize>();
    }
    let effects: usize = sfx::ALL
        .iter()
        .map(|&s| sfx::render_sfx(s, synth::SAMPLE_RATE).len())
        .sum();
    music + effects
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
}
