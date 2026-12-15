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

#[cfg(target_arch = "wasm32")]
use macroquad::experimental::coroutines::start_coroutine;

use crate::content::tracks;

pub use sfx::Sfx;

/// Background rendering of non-default BGMs, one track at a time.
#[cfg(target_arch = "wasm32")]
mod web_bgm {
    use std::collections::VecDeque;

    use macroquad::audio::Sound;
    use macroquad::experimental::coroutines::{Coroutine, stop_coroutine};

    /// A stuck `decodeAudioData` would spin forever; give up after this long.
    pub const JOB_TIMEOUT_SECS: f64 = 20.0;

    pub struct Job {
        pub(super) id: String,
        pub(super) coroutine: Coroutine<(String, Option<Sound>, f64)>,
        pub(super) started: f64,
        pub(super) wall_started: f64,
    }

    impl Job {
        pub fn new(id: String, coroutine: Coroutine<(String, Option<Sound>, f64)>) -> Self {
            Job {
                id,
                coroutine,
                started: macroquad::time::get_time(),
                wall_started: macroquad::miniquad::date::now(),
            }
        }
    }

    #[derive(Default)]
    pub struct State {
        pub(super) pending: VecDeque<String>,
        /// Set by `play_bgm` when the requested track is not loaded yet.
        pub(super) wanted: Option<String>,
        pub(super) job: Option<Job>,
    }

    impl State {
        pub fn push(&mut self, id: String) {
            self.pending.push_back(id);
        }

        /// Pops `wanted`/`current` if queued, otherwise the next track in order.
        pub fn pick_next(&mut self, current: Option<&str>) -> Option<String> {
            let pref = self.wanted.clone().or_else(|| current.map(str::to_owned));
            if let Some(pref) = pref
                && let Some(pos) = self.pending.iter().position(|p| *p == pref)
            {
                self.wanted = None;
                return self.pending.remove(pos);
            }
            self.pending.pop_front()
        }

        pub fn stop_job(&mut self) -> Option<String> {
            self.job.take().map(|job| {
                stop_coroutine(job.coroutine);
                job.id
            })
        }

        /// Drops `id` from the queue, e.g. because its samples arrived directly.
        pub fn forget(&mut self, id: &str) {
            self.pending.retain(|p| p != id);
            if self.wanted.as_deref() == Some(id) {
                self.wanted = None;
            }
            if self.job.as_ref().is_some_and(|job| job.id == id) {
                self.stop_job();
            }
        }
    }
}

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
    #[cfg(target_arch = "wasm32")]
    web: web_bgm::State,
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
        #[cfg(target_arch = "wasm32")]
        let startup_started = macroquad::miniquad::date::now();
        for &s in sfx::ALL {
            let pcm = sfx::render_sfx(s, synth::SAMPLE_RATE);
            match sys.upload(&pcm).await {
                Some(sound) => {
                    sys.sfx.insert(s, sound);
                }
                None => return sys,
            }
            #[cfg(target_arch = "wasm32")]
            macroquad::window::next_frame().await;
        }
        let all_ids: Vec<&'static str> = crate::content::tracks::all_bgms()
            .iter()
            .map(|b| b.id)
            .collect();
        // Only the menu track is needed before the title screen; the rest are
        // rendered one at a time in `update()` so their multi-second synth
        // runs happen while the player is already in the menus.
        #[cfg(target_arch = "wasm32")]
        let ids: Vec<&'static str> = {
            for id in &all_ids {
                if *id != crate::save::DEFAULT_BGM {
                    sys.web.push((*id).to_owned());
                }
            }
            all_ids
                .iter()
                .copied()
                .filter(|id| *id == crate::save::DEFAULT_BGM)
                .collect()
        };
        #[cfg(not(target_arch = "wasm32"))]
        let ids = all_ids;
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
        #[cfg(target_arch = "wasm32")]
        macroquad::logging::info!(
            "startup audio ready in {:.0} ms",
            (macroquad::miniquad::date::now() - startup_started) * 1000.0
        );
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
            #[cfg(target_arch = "wasm32")]
            web: web_bgm::State::default(),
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
        #[cfg(target_arch = "wasm32")]
        self.web.forget(&id);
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
        #[cfg(target_arch = "wasm32")]
        if !self.bgms.contains_key(id) {
            // Not rendered yet: `update` bumps it to the front of the queue.
            self.web.wanted = Some(id.to_owned());
        }
        self.start_current_bgm();
    }

    fn start_current_bgm(&mut self) {
        if !self.enabled || self.bgm_playing {
            return;
        }
        let Some(id) = self.current.as_deref() else {
            return;
        };
        let volume = self.bgm_volume();
        let Some(sound) = self.bgms.get(id) else {
            return;
        };
        let params = PlaySoundParams {
            looped: true,
            volume,
        };
        macroquad::audio::play_sound(sound, params);
        self.bgm_playing = true;
    }

    pub fn stop_bgm(&mut self) {
        if let Some(sound) = self.playing_bgm() {
            macroquad::audio::stop_sound(sound);
        }
        self.current = None;
        self.bgm_playing = false;
        #[cfg(target_arch = "wasm32")]
        {
            self.web.wanted = None;
        }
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

    /// Per-frame hook; macroquad mixes on its own thread, so native has
    /// nothing to do.
    pub fn update(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.update_web_bgm();
    }

    /// Renders one queued BGM per coroutine. The coroutine renders, encodes
    /// and decodes a single track, and must own every input it touches: the
    /// `Send` bound on `start_coroutine` rules out borrowing `&'static Song`
    /// through non-Send registry data, so only the id crosses.
    #[cfg(target_arch = "wasm32")]
    fn update_web_bgm(&mut self) {
        if !self.enabled {
            return;
        }
        let done = self
            .web
            .job
            .as_ref()
            .is_some_and(|job| job.coroutine.is_done());
        if done {
            let job = self.web.job.take().expect("checked above");
            let wall_ms = (macroquad::miniquad::date::now() - job.wall_started) * 1000.0;
            if let Some((id, sound, render_ms)) = job.coroutine.retrieve() {
                match sound {
                    Some(sound) => {
                        macroquad::logging::info!(
                            "bgm {} ready in {wall_ms:.0} ms (render {render_ms:.0} ms)",
                            id
                        );
                        if self.web.wanted.as_deref() == Some(id.as_str()) {
                            self.web.wanted = None;
                        }
                        let was_current = self.current.as_deref() == Some(id.as_str());
                        if let Some(old) = self.bgms.insert(id.clone(), sound) {
                            macroquad::audio::stop_sound(&old);
                        }
                        if was_current {
                            self.start_current_bgm();
                        }
                    }
                    None => {
                        // One broken track must not silence the rest.
                        macroquad::logging::info!(
                            "bgm {} decode failed after {wall_ms:.0} ms, skipping",
                            id
                        );
                    }
                }
            }
        }
        if let Some(job) = &self.web.job
            && macroquad::time::get_time() - job.started > web_bgm::JOB_TIMEOUT_SECS
            && let Some(id) = self.web.stop_job()
        {
            macroquad::logging::info!(
                "bgm {} timed out after {:.0} s, skipping",
                id,
                web_bgm::JOB_TIMEOUT_SECS
            );
        }
        if self.web.job.is_some() {
            return;
        }
        let Some(id) = self.web.pick_next(self.current.as_deref()) else {
            return;
        };
        let coroutine = start_coroutine(render_bgm_job(id.clone()));
        self.web.job = Some(web_bgm::Job::new(id, coroutine));
    }
}

/// Renders one BGM id to a WAV and decodes it, returning `(id, sound, render_ms)`.
/// Runs as a macroquad coroutine so `next_frame`/`decodeAudioData` can yield.
#[cfg(target_arch = "wasm32")]
async fn render_bgm_job(id: String) -> (String, Option<Sound>, f64) {
    let started = macroquad::miniquad::date::now();
    let song = tracks::song(&id).cloned().or_else(|| songs::song(&id));
    let bytes = song.map(|s| {
        let pcm = synth::render_song(&s, synth::SAMPLE_RATE);
        wav::encode_wav(&pcm, synth::SAMPLE_RATE)
    });
    let render_ms = (macroquad::miniquad::date::now() - started) * 1000.0;
    let Some(bytes) = bytes else {
        return (id, None, render_ms);
    };
    let sound = macroquad::audio::load_sound_from_bytes(&bytes).await.ok();
    (id, sound, render_ms)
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
