//! Audio playback on macroquad. All synthesis lives in the pure submodules;
//! samples are wrapped in an in-memory WAV and handed to macroquad. Any load
//! failure is logged once and the system goes silent instead of panicking.

pub mod fx;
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

#[cfg(target_arch = "wasm32")]
use macroquad::experimental::coroutines::start_coroutine;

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

/// Superchat fanfare variants: every (tier, hype-train pitch bucket) pair is rendered
/// once at load, so gameplay never synthesizes mid-run (Android).
pub const SUPERCHAT_VARIANTS: usize = sfx::SuperchatTier::ALL.len() * sfx::SUPERCHAT_PITCH_STEPS;

/// Flat index into the superchat variant table.
pub fn superchat_variant(amount: u32, hype_level: u32) -> usize {
    sfx::SuperchatTier::from_amount(amount).index() * sfx::SUPERCHAT_PITCH_STEPS
        + sfx::superchat_pitch_step(hype_level)
}

/// A loop that stands in for the BGM while a power-up lasts. The BGM keeps playing
/// muted underneath, so it picks up where it would have been once the jingle ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Jingle {
    Superstar,
    /// The last seconds of a Superstar: the same loop, faster.
    SuperstarHurry,
}

impl Jingle {
    const ALL: [Jingle; 2] = [Jingle::Superstar, Jingle::SuperstarHurry];

    fn song(self) -> synth::Song {
        songs::superstar(self == Jingle::SuperstarHurry)
    }
}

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

/// Background rendering of non-default BGMs, one track at a time.
#[cfg(target_arch = "wasm32")]
mod web_bgm {
    use std::collections::VecDeque;

    use macroquad::experimental::coroutines::{Coroutine, stop_coroutine};

    use super::Bgm;

    /// A stuck `decodeAudioData` would spin forever; give up after this long.
    pub const JOB_TIMEOUT_SECS: f64 = 20.0;

    pub struct Job {
        pub(super) id: String,
        pub(super) coroutine: Coroutine<(String, Result<Bgm, String>, f64)>,
        pub(super) started: f64,
        pub(super) wall_started: f64,
    }

    impl Job {
        pub fn new(id: String, coroutine: Coroutine<(String, Result<Bgm, String>, f64)>) -> Self {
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
            let pref = self.wanted.as_deref().or(current);
            let pos = pref.and_then(|p| self.pending.iter().position(|q| q == p));
            if let Some(pos) = pos {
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
    /// Tiered superchat fanfares, indexed by [`superchat_variant`].
    superchat_sfx: Vec<Option<Sound>>,
    bgms: HashMap<String, Bgm>,
    jingles: HashMap<Jingle, Sound>,
    jingle: Option<Jingle>,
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
    #[cfg(target_arch = "wasm32")]
    web: web_bgm::State,
    death: death_fx::State,
}

/// Silence between the end of the death slowdown and the lullaby.
const LULLABY_SILENCE_S: f64 = 1.0;
/// The result-screen lullaby fades in over this long.
const LULLABY_FADE_IN_S: f64 = 2.0;

/// Death music (owner request): when a run is lost the BGM groans to a halt
/// (`fx::tape_stop`), and the result screen loops a lullaby version (`fx::lullaby`).
/// macroquad cannot change a sound's speed, so both are made from the BGM's samples,
/// rendered on a worker thread when the run starts. Native only: wasm has no threads,
/// and there the BGM simply keeps playing.
mod death_fx {
    use macroquad::audio::Sound;

    /// The run BGM's samples and its lullaby, uploaded the first time it plays (an
    /// upload mid-run would cost a frame).
    pub struct Prepared {
        pub id: String,
        pub intro: Vec<i16>,
        /// Samples of `intro` before the body starts (0 when the whole song loops).
        pub intro_len: usize,
        pub body: Vec<i16>,
        /// The lullaby as WAV bytes, encoded on the worker.
        pub lullaby_wav: Vec<u8>,
        pub lullaby: Option<Sound>,
    }

    /// Worker output.
    #[cfg(not(target_arch = "wasm32"))]
    pub struct Rendered {
        pub intro: Vec<i16>,
        pub intro_len: usize,
        pub body: Vec<i16>,
        pub lullaby_wav: Vec<u8>,
    }

    #[derive(Default)]
    pub struct State {
        #[cfg(not(target_arch = "wasm32"))]
        pub job: Option<(String, std::thread::JoinHandle<Rendered>)>,
        pub prepared: Option<Prepared>,
        /// The slowdown, until the next BGM starts, with the `get_time()` it ends at.
        pub tape: Option<(Sound, f64)>,
        /// The lullaby in place of the BGM: the `get_time()` it starts (and fades in)
        /// at, and whether it has started.
        pub lullaby: Option<(Sound, f64, bool)>,
    }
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
    ///
    /// On wasm only the menu track is rendered here; the others arrive later
    /// through `update`, so no progress is reported.
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut, unused_variables))]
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
            {
                macroquad::window::next_frame().await;
            }
        }
        sys.superchat_sfx = Vec::with_capacity(SUPERCHAT_VARIANTS);
        for tier in sfx::SuperchatTier::ALL {
            for step in 0..sfx::SUPERCHAT_PITCH_STEPS {
                let pcm = sfx::render_superchat_tier(tier, step, synth::SAMPLE_RATE);
                match sys.upload(&pcm).await {
                    Some(sound) => sys.superchat_sfx.push(Some(sound)),
                    None => return sys,
                }
                #[cfg(target_arch = "wasm32")]
                macroquad::window::next_frame().await;
            }
        }
        for jingle in Jingle::ALL {
            let pcm = synth::render_song(&jingle.song(), synth::SAMPLE_RATE);
            match sys.upload(&pcm).await {
                Some(sound) => {
                    sys.jingles.insert(jingle, sound);
                }
                None => return sys,
            }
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
        // DESIGN §14.6 counts the bundled/recorded tracks; built-in synth songs
        // are not part of the "Rendering BGM tracks... n/total" line.
        #[cfg(not(target_arch = "wasm32"))]
        let total = ids
            .iter()
            .filter(|id| tracks::song(id).is_some() || tracks::recorded(id).is_some())
            .count();
        let mut done = 0usize;
        #[cfg(not(target_arch = "wasm32"))]
        if total > 0 {
            on_progress(LoadProgress { done, total });
            macroquad::window::next_frame().await;
        }
        for id in ids {
            #[cfg(not(target_arch = "wasm32"))]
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
            #[cfg(not(target_arch = "wasm32"))]
            if is_bundled {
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
            superchat_sfx: Vec::new(),
            bgms: HashMap::new(),
            jingles: HashMap::new(),
            jingle: None,
            current: None,
            bgm_playing: false,
            intro_deadline: None,
            bgm_start: None,
            body_start: None,
            master: master_or_override(1.0),
            bgm_vol: 1.0,
            sfx_vol: 1.0,
            #[cfg(target_arch = "wasm32")]
            web: web_bgm::State::default(),
            death: death_fx::State::default(),
        }
    }

    async fn upload(&mut self, pcm: &[i16]) -> Option<Sound> {
        if !self.enabled {
            return None;
        }
        match upload_pcm(pcm).await {
            Ok(sound) => Some(sound),
            Err(e) => {
                self.fail(&e);
                None
            }
        }
    }

    /// Renders, analyzes and uploads a song, splitting it at the loop point when
    /// it has an intro.
    async fn upload_song(&mut self, song: &synth::Song) -> Option<Bgm> {
        if !self.enabled {
            return None;
        }
        match build_bgm(song).await {
            Ok(bgm) => Some(bgm),
            Err(e) => {
                self.fail(&e);
                None
            }
        }
    }

    /// Uploads a decoded recorded track, splitting it at its loop point the
    /// same way [`AudioSystem::upload_song`] splits a marked synth song.
    async fn upload_recorded(&mut self, recorded: &recorded::Recorded) -> Option<Bgm> {
        if !self.enabled {
            return None;
        }
        match build_recorded_bgm(recorded.intro(), recorded.body()).await {
            Ok(bgm) => Some(bgm),
            Err(e) => {
                self.fail(&e);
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

    fn music_volume(&self) -> f32 {
        (self.master * self.bgm_vol).clamp(0.0, 1.0)
    }

    fn bgm_volume(&self) -> f32 {
        if self.jingle.is_some() {
            0.0
        } else {
            self.music_volume()
        }
    }

    fn apply_bgm_volume(&self) {
        let volume = self.bgm_volume();
        if let Some(bgm) = self.playing_bgm() {
            macroquad::audio::set_sound_volume(&bgm.intro, volume);
            if let Some(body) = &bgm.body {
                macroquad::audio::set_sound_volume(body, volume);
            }
        }
        if let Some(sound) = self.jingle_sound() {
            macroquad::audio::set_sound_volume(sound, self.music_volume());
        }
        if let Some((sound, _)) = &self.death.tape {
            macroquad::audio::set_sound_volume(sound, self.music_volume());
        }
        if let Some((sound, _, true)) = &self.death.lullaby {
            macroquad::audio::set_sound_volume(sound, self.music_volume() * self.lullaby_gain());
        }
    }

    fn jingle_sound(&self) -> Option<&Sound> {
        if !self.enabled {
            return None;
        }
        self.jingles.get(&self.jingle?)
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

    /// Plays the tiered superchat fanfare that matches `amount` and the hype train.
    pub fn play_superchat(&mut self, amount: u32, hype_level: u32) {
        let volume = self.sfx_volume();
        if !self.enabled || volume <= 0.0 {
            return;
        }
        let Some(sound) = self
            .superchat_sfx
            .get(superchat_variant(amount, hype_level))
            .and_then(Option::as_ref)
        else {
            return;
        };
        let params = PlaySoundParams {
            looped: false,
            volume,
        };
        macroquad::audio::play_sound(sound, params);
    }

    /// Plays `id`, stopping the previous track. No-op if `id` is already
    /// current. Songs with a loop region play their intro once and then loop
    /// the body; the rest loop whole through the device's own looping.
    pub fn play_bgm(&mut self, id: &str) {
        self.set_jingle(None);
        let had_death_fx = self.stop_death_fx();
        if self.current.as_deref() == Some(id) && !had_death_fx {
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

    /// Starts `current` on the device unless it is already playing or its Bgm
    /// is not loaded; the intro plays once and the body loops.
    fn start_current_bgm(&mut self) {
        if !self.enabled || self.bgm_playing {
            return;
        }
        let Some(id) = self.current.as_deref() else {
            return;
        };
        let volume = self.bgm_volume();
        let Some(bgm) = self.bgms.get(id) else {
            return;
        };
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

    /// Swaps the BGM for `jingle` (or back with `None`). Switching between jingles restarts
    /// the new one from its top; asking for the one already playing is a no-op.
    pub fn set_jingle(&mut self, jingle: Option<Jingle>) {
        if self.jingle == jingle {
            return;
        }
        if let Some(old) = self.jingle_sound() {
            macroquad::audio::stop_sound(old);
        }
        self.jingle = jingle;
        self.apply_bgm_volume();
        if let Some(sound) = self.jingle_sound() {
            macroquad::audio::play_sound(
                sound,
                PlaySoundParams {
                    looped: true,
                    volume: self.music_volume(),
                },
            );
        }
    }

    pub fn current_jingle(&self) -> Option<Jingle> {
        self.jingle
    }

    pub fn stop_bgm(&mut self) {
        self.set_jingle(None);
        self.stop_death_fx();
        self.silence_bgm();
        self.current = None;
        #[cfg(target_arch = "wasm32")]
        {
            self.web.wanted = None;
        }
    }

    /// Silence the BGM for a while (stage transition); [`Self::resume_bgm`] restarts it.
    pub fn hold_bgm(&mut self) {
        self.silence_bgm();
    }

    /// Restart the held BGM from its top.
    pub fn resume_bgm(&mut self) {
        self.start_current_bgm();
    }

    /// Stop the BGM's sounds but keep `current`, so it can restart from the top.
    fn silence_bgm(&mut self) {
        if let Some(bgm) = self.playing_bgm() {
            macroquad::audio::stop_sound(&bgm.intro);
            if let Some(body) = &bgm.body {
                macroquad::audio::stop_sound(body);
            }
        }
        self.bgm_playing = false;
        self.intro_deadline = None;
        self.bgm_start = None;
        self.body_start = None;
    }

    /// Stop the death slowdown and lullaby; true if one was playing.
    fn stop_death_fx(&mut self) -> bool {
        let mut any = false;
        if let Some((sound, _)) = self.death.tape.take() {
            macroquad::audio::stop_sound(&sound);
            any = true;
        }
        if let Some((sound, _, _)) = self.death.lullaby.take() {
            macroquad::audio::stop_sound(&sound);
            any = true;
        }
        any
    }

    /// Volume share of the lullaby while it fades in.
    fn lullaby_gain(&self) -> f32 {
        self.death.lullaby.as_ref().map_or(1.0, |(_, start, _)| {
            ((macroquad::time::get_time() - start) / LULLABY_FADE_IN_S).clamp(0.0, 1.0) as f32
        })
    }

    /// Start rendering the death effects for BGM `id` in the background (once per track:
    /// a rerun with the same BGM reuses them). Call as a run starts, before its BGM plays.
    #[cfg_attr(target_arch = "wasm32", allow(unused_variables))]
    pub fn prepare_death_fx(&mut self, id: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let id = id.to_owned();
            if !self.enabled
                || self.death.prepared.as_ref().is_some_and(|p| p.id == id)
                || self
                    .death
                    .job
                    .as_ref()
                    .is_some_and(|(job_id, _)| *job_id == id)
            {
                return;
            }
            let Some(bgm) = self.bgms.get(&id) else {
                return;
            };
            let intro_len = if bgm.body.is_some() {
                (bgm.intro_len.as_secs_f64() * f64::from(synth::SAMPLE_RATE)).round() as usize
            } else {
                0
            };
            let Some(source) = death_source(&id) else {
                return;
            };
            let job = std::thread::spawn(move || {
                let (intro, body) = source();
                let lullaby = fx::lullaby(&body, synth::SAMPLE_RATE);
                let lullaby_wav = if lullaby.is_empty() {
                    Vec::new()
                } else {
                    wav::encode_wav(&lullaby, synth::SAMPLE_RATE)
                };
                death_fx::Rendered {
                    intro,
                    intro_len,
                    body,
                    lullaby_wav,
                }
            });
            self.death.job = Some((id, job));
        }
    }

    /// Native: pick up the finished death-effect render.
    #[cfg(not(target_arch = "wasm32"))]
    fn update_death_fx(&mut self) {
        if !self
            .death
            .job
            .as_ref()
            .is_some_and(|(_, job)| job.is_finished())
        {
            return;
        }
        let (id, job) = self.death.job.take().expect("checked above");
        let Ok(r) = job.join() else {
            return;
        };
        self.death.prepared = Some(death_fx::Prepared {
            id,
            intro: r.intro,
            intro_len: r.intro_len,
            body: r.body,
            lullaby_wav: r.lullaby_wav,
            lullaby: None,
        });
    }

    /// The run was lost: replace the BGM with its slowdown from where it is now. Does
    /// nothing until the effects for this BGM are ready (the BGM keeps playing).
    pub fn start_death_slowdown(&mut self) {
        self.set_jingle(None);
        if !self.enabled || !self.bgm_playing || self.death.tape.is_some() {
            return;
        }
        let Some(id) = self.current.as_deref() else {
            return;
        };
        let (Some(p), Some(bgm)) = (self.death.prepared.as_ref(), self.bgms.get(id)) else {
            return;
        };
        if p.id != id || p.body.is_empty() {
            return;
        }
        let Some(start) = self.bgm_start else {
            return;
        };
        let sr = synth::SAMPLE_RATE as f32;
        let intro_s = p.intro_len as f32 / sr;
        let body_s = p.body.len() as f32 / sr;
        let at = spectrum::playhead(
            macroquad::time::get_time(),
            start,
            self.body_start,
            if bgm.body.is_some() { intro_s } else { body_s },
            if bgm.body.is_some() { body_s } else { 0.0 },
        );
        let offset = (at.seconds * sr) as usize;
        let index = match at.segment {
            spectrum::Segment::Body => p.intro_len + offset,
            spectrum::Segment::Intro => offset,
        };
        let stream = fx::Stream {
            intro: &p.intro,
            intro_len: p.intro_len,
            body: &p.body,
        };
        let pcm = fx::tape_stop(&stream, index, synth::SAMPLE_RATE);
        let Some(sound) = load_now(&wav::encode_wav(&pcm, synth::SAMPLE_RATE)) else {
            return;
        };
        self.silence_bgm();
        macroquad::audio::play_sound(
            &sound,
            PlaySoundParams {
                looped: false,
                volume: self.music_volume(),
            },
        );
        let ends = macroquad::time::get_time() + f64::from(fx::TAPE_STOP_S);
        self.death.tape = Some((sound, ends));
    }

    /// The result screen is up: once the slowdown has ended and [`LULLABY_SILENCE_S`] of
    /// silence has passed, start the lullaby of the run BGM and fade it in over
    /// [`LULLABY_FADE_IN_S`]; or bring the BGM back when there is no lullaby.
    pub fn play_lullaby(&mut self) {
        if !self.enabled || self.death.lullaby.is_some() {
            return;
        }
        let current = self.current.clone();
        let lullaby = match self
            .death
            .prepared
            .as_mut()
            .filter(|p| Some(p.id.as_str()) == current.as_deref())
        {
            Some(p) if p.lullaby.is_none() && !p.lullaby_wav.is_empty() => {
                p.lullaby = load_now(&p.lullaby_wav);
                p.lullaby.clone()
            }
            Some(p) => p.lullaby.clone(),
            None => None,
        };
        let Some(lullaby) = lullaby else {
            if self.stop_death_fx() {
                self.start_current_bgm();
            }
            return;
        };
        self.silence_bgm();
        let now = macroquad::time::get_time();
        let quiet_from = self
            .death
            .tape
            .as_ref()
            .map_or(now, |(_, ends)| ends.max(now));
        self.death.lullaby = Some((lullaby, quiet_from + LULLABY_SILENCE_S, false));
    }

    /// Start the scheduled lullaby when its time comes, silent at first (it fades in).
    fn update_lullaby(&mut self) {
        let Some((sound, start, started)) = &mut self.death.lullaby else {
            return;
        };
        if *started || macroquad::time::get_time() < *start {
            return;
        }
        *started = true;
        macroquad::audio::play_sound(
            sound,
            PlaySoundParams {
                looped: true,
                volume: 0.0,
            },
        );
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
        self.apply_bgm_volume();
    }

    /// Per-frame hook: starts the loop body when the intro's time is up. The
    /// intro keeps ringing (release tail) and is stopped once it has ended.
    pub fn update(&mut self) {
        #[cfg(target_arch = "wasm32")]
        self.update_web_bgm();
        #[cfg(not(target_arch = "wasm32"))]
        self.update_death_fx();
        self.update_lullaby();
        if self.lullaby_gain() < 1.0 {
            self.apply_bgm_volume();
        }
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
            if let Some((id, bgm, render_ms)) = job.coroutine.retrieve() {
                match bgm {
                    Ok(bgm) => {
                        macroquad::logging::info!(
                            "bgm {} ready in {wall_ms:.0} ms (render {render_ms:.0} ms)",
                            id
                        );
                        if self.web.wanted.as_deref() == Some(id.as_str()) {
                            self.web.wanted = None;
                        }
                        let was_current = self.current.as_deref() == Some(id.as_str());
                        if let Some(old) = self.bgms.insert(id.clone(), bgm) {
                            macroquad::audio::stop_sound(&old.intro);
                            if let Some(body) = &old.body {
                                macroquad::audio::stop_sound(body);
                            }
                        }
                        if was_current {
                            self.start_current_bgm();
                        }
                    }
                    Err(e) => self.fail(&e),
                }
            }
        }
        let expired = self.web.job.as_ref().is_some_and(|job| {
            macroquad::time::get_time() - job.started > web_bgm::JOB_TIMEOUT_SECS
        });
        if expired && let Some(id) = self.web.stop_job() {
            self.fail(&format!(
                "bgm {id} timed out after {:.0} s",
                web_bgm::JOB_TIMEOUT_SECS
            ));
        }
        if !self.enabled || self.web.job.is_some() {
            return;
        }
        let Some(id) = self.web.pick_next(self.current.as_deref()) else {
            return;
        };
        let coroutine = start_coroutine(render_bgm_job(id.clone()));
        self.web.job = Some(web_bgm::Job::new(id, coroutine));
    }
}

/// Samples of a BGM for the death effects, rendered on the worker: `(intro, body)`, the
/// intro empty when the whole song loops. `None` for tracks with no source here
/// (custom files added as raw samples).
#[cfg(not(target_arch = "wasm32"))]
fn death_source(id: &str) -> Option<impl FnOnce() -> (Vec<i16>, Vec<i16>) + Send + 'static> {
    enum Source {
        Recorded(&'static recorded::Recorded),
        Song(synth::Song),
    }
    let source = match tracks::recorded(id) {
        Some(r) => Source::Recorded(r),
        None => Source::Song(tracks::song(id).cloned().or_else(|| songs::song(id))?),
    };
    Some(move || match source {
        Source::Recorded(r) => match r.body() {
            Some(body) => (r.intro(), body),
            None => (Vec::new(), r.intro()),
        },
        Source::Song(song) => {
            if song.intro_steps() == 0 {
                (Vec::new(), synth::render_song(&song, synth::SAMPLE_RATE))
            } else {
                (
                    synth::render_intro(&song, synth::SAMPLE_RATE),
                    synth::render_loop(&song, synth::SAMPLE_RATE),
                )
            }
        }
    })
}

/// Load WAV bytes without an executor: on native targets the load finishes on the first
/// poll.
#[cfg(not(target_arch = "wasm32"))]
fn load_now(wav: &[u8]) -> Option<Sound> {
    use std::future::Future as _;
    use std::task::{Context, Poll, Waker};
    let mut fut = std::pin::pin!(macroquad::audio::load_sound_from_bytes(wav));
    match fut.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(Ok(sound)) => Some(sound),
        _ => None,
    }
}

/// wasm never prepares death effects, so there is nothing to load.
#[cfg(target_arch = "wasm32")]
fn load_now(_wav: &[u8]) -> Option<Sound> {
    None
}

/// Encodes `pcm` as a WAV and hands it to macroquad.
async fn upload_pcm(pcm: &[i16]) -> Result<Sound, String> {
    let bytes = wav::encode_wav(pcm, synth::SAMPLE_RATE);
    macroquad::audio::load_sound_from_bytes(&bytes)
        .await
        .map_err(|e| format!("could not load sound ({e:?})"))
}

/// Renders, analyzes and uploads a song, splitting it at the loop point when
/// it has an intro. The two buffers share the sample at the join, so the
/// handoff is as gapless as the loop wrap itself.
async fn build_bgm(song: &synth::Song) -> Result<Bgm, String> {
    if song.intro_steps() == 0 {
        let pcm = synth::render_song(song, synth::SAMPLE_RATE);
        let intro = upload_pcm(&pcm).await?;
        return Ok(Bgm {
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
    let body = upload_pcm(&body_pcm).await?;
    let intro = upload_pcm(&intro_pcm).await?;
    Ok(Bgm {
        intro,
        body: Some(body),
        intro_len: samples_duration(song.intro_len(synth::SAMPLE_RATE)),
        spectrum: BgmSpectrum {
            intro: Some(spectrum::analyze(&intro_pcm, synth::SAMPLE_RATE)),
            body: Some(spectrum::analyze(&body_pcm, synth::SAMPLE_RATE)),
        },
    })
}

/// Uploads a decoded recorded track, splitting it at its loop point the same
/// way [`build_bgm`] splits a marked synth song.
async fn build_recorded_bgm(
    intro_pcm: Vec<i16>,
    body_pcm: Option<Vec<i16>>,
) -> Result<Bgm, String> {
    let envelope = |pcm: &[i16]| spectrum::analyze(pcm, synth::SAMPLE_RATE);
    let intro_spectrum = envelope(&intro_pcm);
    let body_spectrum = body_pcm.as_deref().map(envelope);
    let intro = upload_pcm(&intro_pcm).await?;
    let body = match &body_pcm {
        Some(pcm) => Some(upload_pcm(pcm).await?),
        None => None,
    };
    Ok(Bgm {
        intro,
        body,
        intro_len: samples_duration(intro_pcm.len()),
        spectrum: BgmSpectrum {
            intro: Some(intro_spectrum),
            body: body_spectrum,
        },
    })
}

/// Renders one BGM id and builds it, returning `(id, bgm, render_secs)`. Runs
/// as a macroquad coroutine so `next_frame`/`decodeAudioData` can yield.
#[cfg(target_arch = "wasm32")]
async fn render_bgm_job(id: String) -> (String, Result<Bgm, String>, f64) {
    let started = macroquad::time::get_time();
    let bgm = if let Some(recorded) = tracks::recorded(&id) {
        build_recorded_bgm(recorded.intro(), recorded.body()).await
    } else {
        let song = tracks::song(&id)
            .cloned()
            .or_else(|| songs::song(&id))
            .unwrap_or_else(empty_song);
        build_bgm(&song).await
    };
    (id, bgm, macroquad::time::get_time() - started)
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
/// count. Used by `--test-music-render` to exercise the synth headlessly.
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
    fn a_new_track_or_stop_drops_the_jingle() {
        let mut a = AudioSystem::disabled();
        a.play_bgm("sketchbook_debut");
        a.set_jingle(Some(Jingle::Superstar));
        a.set_jingle(Some(Jingle::SuperstarHurry));
        assert_eq!(a.current_jingle(), Some(Jingle::SuperstarHurry));
        a.play_bgm("sketchbook_debut");
        assert_eq!(a.current_jingle(), None, "same id still drops it");
        a.set_jingle(Some(Jingle::Superstar));
        a.stop_bgm();
        assert_eq!(a.current_jingle(), None);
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
