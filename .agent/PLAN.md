# PLAN — OSHI HOP: 50/50 (engineering)

Vertical jumper in Rust + macroquad themed on weeb/VTuber/gacha culture, with unlockable
characters, BGMs, cosmetics and backgrounds. Taste, content, names, copy and economy live in
`.agent/DESIGN.md` (+ `DESIGN-BACKGROUNDS.md`, `DESIGN-ROSTER.md`); this file covers how it is built.
Chat triggers and volume: `docs/chat-triggers.md`.

## Hard constraints
- Nothing gets installed on the host. Every build, test, lint and APK runs in podman (rootless; no docker)
  through the Makefile.
- Host: Fedora 45, Wayland + Xwayland (`DISPLAY=:0`), PipeWire, SELinux enforcing, NVIDIA GPU. The build
  image is `fedora:45` (same glibc), so `target/release/slop-doodlejump` runs directly on the host.
- Targets: Linux, Windows, macOS, Android, and wasm32 (web build on master, merged from `web-port`).

## Stack
- Rust edition 2024, stable toolchain inside the image.
- `macroquad 0.4` (with `audio`) for window, drawing, input and sound on every target.
- `midly` for MIDI import, `lewton` to decode the built Vorbis BGM tracks (pure Rust: Android + wasm),
  `serde` + `serde_json` for the save file. In-house xorshift RNG. `ffmpeg` only runs at build time.

## Commands
- `make build` / `make test` / `make lint` (clippy `--all-targets -D warnings` + `fmt --check`) /
  `make fmt` / `make smoke` (headless sim, no window) / `make run VOLUME=0` (host).
- `--volume <0..1>` pins the master volume for one process without touching the save. Agents always
  pass `--volume 0` (see AGENTS.md). Screenshot modes default to 0 when it is omitted.
- `--help` prints every supported flag (including the `SHOT_SCREENS` names) and exits.
- Android: `make android-image && make android ANDROID_ARGS="--crate ."` → `android/dist/oshi-hop.apk`.
- Screenshot QA (host binary, after `make build`):
  - `--screen-shot <screen> <png>` with a screen from `app::SHOT_SCREENS`; optional `--skin <id>` (equips any
    item id, so `--skin line` previews a trail in `play_demo`),
    `--background <id>`, `--height <m>`.
  - `--gallery-shot <png>` with `--page n`, `--height h`, `--skin n`, `--shatter t`, `--flip`.
  - `--gallery` opens the gallery interactively. `--force-unlock` unlocks everything for the session only.
  - `--height <m>` without a capture flag boots a debug run at that height (stage included), unlocked, never saved.
  - In-game debug menu (phones too): tap the SETTINGS title 5 times (each within 1.5 s). START AT 2,450 M / 4,950 M
    switch the session to debug mode like `--height` (`Ctx::enter_debug`: pending changes are saved first, then
    everything reads unlocked and nothing is saved until the app restarts). Capture: `settings_debug`.
  - Stage captures: `play_stage_line` (the 2,500 m line ahead), `play_stage_bubble|clear|reveal` (the transition
    at 0.3 s, 1.45 s, 2.75 s), `play_stage_2` (3,000 m), `play_worlds_end` (5,600 m).
  - View at most ~10 screenshots per task: agents have died from reading too many images.

## Handoff notes (2026-12-16)
Read these before changing anything; they are the traps an earlier session hit.
- **Parallel sessions on master.** The owner and other agents commit to `master` at the same time, and uncommitted
  edits in the main checkout (chat `.md` files, README, web files) are theirs. Use `git worktree` isolation, stage
  explicit paths only, never revert foreign commits, and `git stash list` may hold their work: leave it alone.
- **Silent runs.** Every launch of the game binary passes `--volume 0` (AGENTS.md).
- **Item unlock sources** (`content::Source`): `Default`, `Gacha` (the only one in banner pools), `Achievement(id)`,
  `Signature(oshi)` (14 props, 5 copies of the oshi) and `Owns(&[oshi ids])` (a BGM unlocked once every listed oshi
  is owned). `Owns` is set by a bundled track's sidecar: `unlock = own peli_can chen_ching` (the `30k` track).
  `SaveData::grant_owned_set_unlocks` runs after a new oshi is pulled (toast `NEW BGM: ...` via
  `PullResult::set_unlocked`) and in `sanitize` (existing saves). `unlock_def` checks the saved list directly so
  registry-local test items stay idempotent. New unlock kinds need a `lock_text` arm in `src/ui.rs`, the jukebox
  sub-line and the wardrobe label.
- **Prices:** oshi banner 1x 100 / 10x 900; merch and BGM banners 1x/5x/10x at a flat 1,000 per pull
  (`economy::pull_counts`, `pull_price`, `MERCH_PULL_PRICE`).
- **Starters:** Sketchbook Debut, 50/50 Heartbreak and Club Room Coffee Break are `Source::Default`; new saves start
  with shuffle ON.
- **Names:** `ItemKind::Hat` is shown as PROP and the stage banner as MERCH BANNER; ids are unchanged.
- **Doomed detector:** `update_doomed` keeps the raw BFS verdict (`soft_lock_raw`, refreshed every `SOFT_LOCK_CHECK_STEPS`)
  separate from the confirmed `soft_locked`; the 2 s `DOOMED_CONFIRM_S` timer counts the raw verdict, so it must never be
  reset by the frames the BFS does not run. Fuzz tests `fuzz_finds_no_missed_or_false_doom` (default) and the `#[ignore]`d
  `fuzz_doomed_detector_sweep` guard it; tests that use `with_char` zero the delay and cannot catch timing bugs.
- **Superchat feedback:** tiers (small <10, medium 10-15, big >=16) drive coins, SFX and chip color; the hype-train payout
  multiplier is applied in `game.rs` after the chat roll so money stays independent of the CHAT setting.
- **Tests must not pin chat pool sizes** (the owner trims `assets/chat/*.md`); check non-empty only.
- **Web:** `make web-online` (http) and `make web-offline` (file://) are separate; `make web` builds both.

## Layout
Module roots use `foo.rs` + `foo/sub.rs`, never `foo/mod.rs`. `src/lib.rs` declares the modules,
`src/main.rs` is a thin binary (arg parsing, window config).

| Module | Contents |
|---|---|
| `app.rs` | Screen state machine, fixed 60 Hz timestep, input mapping, shot mode |
| `content.rs`, `content/` | Static item tables; `milestones.rs` (parses `assets/milestones.ini`, one `[[item]]` per milestone with its `condition`), `characters.rs` (parses the per-oshi INIs), `copy.rs` (player-facing UI strings; danmaku chat lines live in `assets/chat/`), `tracks.rs` (BGM registry: built-in + bundled MIDI/recorded + custom MIDI), `backgrounds.rs`, `ini.rs` (the shared INI reader) |
| `economy.rs` | Banners, pulls, the oshi 10-pull 50/50 cycle, run payout, achievements (pure) |
| `save.rs` | `SaveData` (serde, `#[serde(default)]`), atomic write, data/MIDI dirs |
| `game.rs`, `game/` | Run simulation: player, platforms + generator, entities, events, danmaku chat, HUD, particles |
| `audio.rs`, `audio/` | Synth, built-in songs, SFX, WAV encoding, MIDI importer, recorded Vorbis decoder |
| `render.rs`, `render/` | Palette, shapes/sketch helpers, characters, hats, cosmetics, backgrounds, platforms, drawn icons, logo, QA gallery |
| `ui.rs`, `ui/` | Screens (title, main menu, char select, gacha, wardrobe, jukebox, achievements, settings, play) and widgets |

## Conventions
- Logical resolution 480x960 (2:1, owner's choice: fills most of a phone and fits a 1080p desktop), letterboxed through
  `Camera2D` on resize; the desktop window and captures are 480x960.
  Layouts were first drawn for 480x800: `render::BASE_H` is that height and `render::EXTRA_H` (160) what each screen
  spreads into (bottom bars `+ EXTRA_H`, centered blocks and modals `+ EXTRA_H / 2`, scroll views `h + EXTRA_H`). The run
  view is taller upward: the camera starts at `-EXTRA_H` and `CAMERA_LEAD`, `FALL_LINE`, `CULL_BELOW` add `EXTRA_H`, so
  the player sits as far above the bottom edge as before and more of the stage ahead shows.
- Pure logic (physics, generator, economy, synth, MIDI, content) has no macroquad types and is unit-tested
  in `#[cfg(test)] mod tests` inside the module, so tests run without a display.
- Content ids are snake_case `&'static str`. The save stores ids, never indices, and ids never change once
  shipped, even when the display name does. Old saves must keep loading.
- Corrupt save → renamed to `save.json.bak` and the game starts fresh; never crash.
- Platform-specific code (filesystem, JNI, `Instant`, threads, audio buffer creation) stays behind small
  functions so the `web-port` branch can merge master with `cfg(wasm32)` seams.
- No per-frame allocation-heavy drawing (Android). Static background layers are cached as prebuilt `Mesh`
  vertex lists; no render targets.
- Keyboard shortcut hints are drawn keycaps (`widgets::button_with_key`, `icons::keycap_label`), never `(R)` text, and
  are hidden on touch devices (`Ctx::touch_device`: Android, a touch-first browser via `oshi_touch_screen` in
  `web/oshi_clock.js`, or any touch seen this session); prose prompts that name keys pick a touch wording with `Ctx::hint`.
- Icons are drawn (`render/icons.rs`: `fn name(c: Vec2, size: f32, color: Color)`, 2 px ink outline) and
  used through `widgets::icon_button`. Real-word labels (`OWNED`, `TARGET`, `AI GENERATED`) and `+N`
  number gains are fine. ORIGINAL / PARODY exist only as border/accent colors, never as text.

## Chat lines (`assets/chat/`)
Every danmaku pool is one editable Markdown file, `assets/chat/<event>.md` (`background/<bg_id>.md`
for the per-background ambient lines), embedded with `include_str!` and loaded once by `copy.rs`
through `text_lines`: one message per line, `#` headings and `<!-- ... -->` comments are skipped.
Attribute markers (`{count: N}`, `{superchat: true|false}`, the `{k}` milestone placeholder) stay
inline on the line, as they did in the old Rust arrays; docs/chat-triggers.md says which trigger draws
from which file. Adding a pool means a file plus one `chat_pools!` row in
`src/content/copy.rs`; a test fails on an orphan file or a file no pool reads.

## Character text (`assets/characters/`)
Every oshi has one editable file, `assets/characters/<id>.ini`, embedded by `build.rs` (the file stem
is the stable id). `src/content/characters.rs` parses them once at startup in `characters::ORDER` (the
roster/char-select order). Edit the INI to change a character's copy, no code change needed.
- Keys (all required): `name`, `archetype`, `blurb`, `reveal`. Extra reveal lines are `reveal2`,
  `reveal3`, ... Each is a main-menu/gacha line; the menu bubble picks one at random, never repeating
  the previous line back to back.
- `archetype` is the card's header line and must stay short (about 38 characters at most, the longest
  existing one is 39) or it overflows the box. Put anything extra in `blurb`, the description.
- `#` lines are comments. The franchise nod goes in one: `credits = Re:Zero (Rem)` (franchise + character).
  Comments are never shown.
- Values are ASCII only. Character names and blurbs do **not** live in `src/content.rs` or
  `assets/blurbs.md`; the `ItemDef` rows for characters carry `name: ""` and read the INI through
  `content::item_name`. Non-character blurbs stay in `assets/blurbs.md`; generic gacha lines stay in
  `assets/gacha_lines.md`.
- Adding an oshi: drop `assets/characters/<id>.ini`, add the id to `characters::ORDER` and a
  `Source::Gacha` row in `content::ITEMS`, then give it a sprite in `src/render/characters/` (until
  then it falls back to Mochi-tan's drawing and a default hat anchor).

## Save and data paths
- Save: env `OSHI_HOP_SAVE`, else `data_dir()/save.json`. Desktop `data_dir()` =
  `$XDG_DATA_HOME/oshi-hop` or `~/.local/share/oshi-hop`. Android = `Context.getFilesDir()` via JNI
  (fallback `/data/data/dev.tinaotoge.oshihop/files`).
- Custom MIDI: env `OSHI_HOP_MIDI_DIR`, else `data_dir()/midi/`.
- Save codes (Settings > EXPORT / IMPORT SAVE, `src/save/transfer.rs`): `OSHIHOP1:` + unpadded standard base64
  (not base64url: Discord italicizes `_..._`) of the deflated compact JSON; a full-unlock save is ~1,800 chars, and
  a test keeps it under Discord's 2,000. Import finds the prefix anywhere in the pasted text, sanitizes like a load,
  keeps this device's Settings-screen preferences (`SaveData::keep_device_settings`) and asks before overwriting.
  Text clipboard: `src/clipboard.rs` (arboard on desktop, miniquad's activity clipboard on Android, async
  `web/oshi_clipboard.js` read/write on web; reading is request + poll everywhere).

## BGM pipeline
UX in DESIGN §14.
- All bundled BGM sources live in `assets/bgm/`: `*.mid` plus recorded `*.webm`, `*.mp3`, `*.opus`,
  `*.ogg`, each with an optional same-stem `<stem>.ini` sidecar. `build.rs` embeds them into
  `$OUT_DIR/bundled_bgm.rs` as `BundledBgm { file, kind, bytes, ini }`.
  - MIDI files are embedded as-is and imported at startup by `audio::midi`.
  - Recorded files are transcoded at build time with `ffmpeg` to mono 44.1 kHz Ogg Vorbis
    (`-c:a libvorbis -q:a 3`, ~96 kbps) in OUT_DIR, then embedded. Pure-Rust Opus decoding is not
    dependable, so the build pays the decode once; `lewton` (pure Rust, so Android and wasm too) reads
    the Vorbis at runtime in `audio::recorded`.
  - `ffmpeg` is in both containerfiles (`ffmpeg-free` on fedora:45, `ffmpeg` on the android image). When
    it is missing or a file fails, `build.rs` prints a `cargo:warning`, skips that track, and the build
    still succeeds. `cargo:rerun-if-changed` is emitted for every source and sidecar.
- A bundled track's id is always its file name without extension (`30k.webm` -> `30k`). There is no
  `id` or `order` key: renaming a file changes its save key (add the old id to `RENAMED_TRACK_IDS` in
  `src/save.rs`), and bundled tracks are listed by file name.
- Sidecar keys (all optional, `src/content/ini.rs` parses them): `title` (default: the file name with
  `_` as spaces, title-cased), `description` (Jukebox mood line), `credits`, `icon`
  (`music_note|heart|shield|sparkle|check|coin`), `unlock` (`gacha|default|<achievement id>|own <oshi id> ...`;
  `own` lists oshi ids and the track unlocks once every one of them is owned — such tracks are off the gacha banners).
  - MIDI-only: `bpm_scale`, `channel.<0-15> = <preset>`, `start_bar`, and `loop_start`/`loop_end` (MIDI
    ticks).
  - Audio-only: `loop_start`/`loop_end` in **seconds** (default: the whole file loops), `volume`
    (gain `0..=2`, default `1`); the loop points clamp to the track length.
  - Unknown keys warn and are ignored. Bundled tracks only add rows; they never replace a built-in BGM
    slot. A file that is missing or fails to parse/transcode is hidden from Jukebox and gacha.
- Runtime custom files in `<data dir>/midi/` stay MIDI-only and are always owned, never in gacha.
  Optional same-name `.ini` sidecar (`title`, `description`, `credits`, `icon`; other keys ignored).
  Tracks load once at startup, with no rescan.
- Limits: MIDI file ≤ 1 MiB, loop body ≤ 300 s (`midi::MAX_LOOP_SECONDS`), ≤ 32 custom files, 40 min
  total rendered audio (`tracks::MAX_TOTAL_SECONDS`; a recorded track counts its whole decoded length).
  Files over a limit show as broken rows.
- Import: ticks quantized to 16th steps, first tempo only, reduced to NES-style roles (skyline lead, bass,
  one ≤ 2-note harmony, ch 10 drums → noise kit). Sidecar `channel.N` overrides win.
- Loop markers: `loopStart`/`loopEnd` marker or cue events (or sidecar ticks/seconds) play the intro once,
  then loop the body. Playback uses two sounds (intro one-shot, looped body) switched from
  `audio::update()`; recorded tracks use the same two-buffer split.
- Music policy: built-in BGMs are original. Third-party arrangements only come in as MIDI files the owner
  supplies. Agents never transcribe, compose from memory or download songs. Tests use generated MIDI only.

## Run intro
`src/ui/play/intro.rs`, chosen by `Dest::NewRun(RunIntro)`: `Full` from the main menu (3-2-1 in a camera
viewfinder with a per-digit sweep over a pause button, which then morphs into play; the character fades in mid-screen
and drops onto the start pad while "we are LIVE!" shows; 3 s), `Short` from RUN IT BACK and the pause menu's restart
(1, "we are BACK"; 1 s), `None` for `--event` runs and captures. `Play::new` picks the run BGM and calls
`prepare_death_fx` at once, so the effects render during the countdown; the countdown is silent (tick SFX) and the BGM
and BGM chat start on `Cue::Live`; the run steps from `Cue::Land`. A tap or key skips to the entrance; the pause
key/button pauses it. The words fade over the first 1.5 s of play. Timings live in the `FULL`/`SHORT` timelines.

## Text rendering
`src/render/glyphs.rs` is the game's own glyph cache (fontdue rasterizer, one fixed 2048 px shelf-packed atlas, a new
glyph uploads only its own pixels). macroquad's text is not used: its atlas re-uploads the whole texture per new glyph
and doubles itself on an edge off-by-one, which grew to 8192 px and stalled phones. All text goes through `render.rs`
(`draw_text`, `draw_text_rot`, `draw_display`, `text_width`, `warm_text`). Raster sizes snap to a ladder
(`glyph_raster_px`); animated text (pops, pulses) must animate `draw_display`'s `zoom`, never the size, and screens
that will draw new glyphs mid-play warm them first (`danmaku::warm_glyphs`, `hud::warm_glyphs`, `intro::warm_glyphs`).
Money is always shown with the drawn gold coin, never `$`: `render::money_icon` for a standalone icon, and the
`render::COIN` character (Unicode private use) inside any text, e.g. `format!("+{COIN}{n}")`, which the glyph renderer
lays out like a letter and draws as `icons::coin` (fading with the text).

## Death animation and music
- `GameState::start_dying` replaces the instant game over: the world freezes (only chat, particles and hype keep
  ticking), `GameEvent::DeathStarted` fires, and `Died` + `over` come when `step_dying` has the player off-screen.
  Fall deaths (`DeathAnim::Fall`) wait `DEATH_FALL_PAUSE_S`, then hop up from below the screen gray with `Pose::flail`
  (arms and feet in `characters::body`); enemy deaths (`DeathAnim::Enemy`) freeze gray (`Pose::gray`), tip 90 degrees
  onto their back (counter-clockwise when facing right), then drop. Run time stops at the fatal moment. QA captures: `--screen-shot play_death_fall|play_death_enemy`.
- Music (`src/audio/fx.rs`, `audio.rs` `death_fx`): macroquad cannot change playback speed, so `Play::new` calls
  `prepare_death_fx`, a worker thread that renders the run BGM's samples and its lullaby (two semitones up, 0.88x
  tempo via resample + WSOLA, warble, low-pass, crossfaded seam; at most 60 s of the loop). `DeathStarted` swaps the
  BGM for `fx::tape_stop` from the current playhead; `Play::finish` schedules the lullaby: it starts `LULLABY_SILENCE_S`
  after the slowdown ends and fades in over `LULLABY_FADE_IN_S` (the lullaby WAV is encoded on the worker and loaded only then,
  so no upload happens mid-run); the next `play_bgm` stops both. Effects are skipped until the worker is done, and on wasm (no threads).

## Stages
DESIGN §2.8. `src/game/stages.rs` holds `Stage` (lines, titles, which mechanics apply), `background_height` and the
`Shift` transition timeline. `GameState::check_stage` starts a shift on crossing a line; `step_shift` clears and
regenerates; `place_safe_pad` + `Generator::restart_at` rebuild the layout around a safe pad (also used by
`start_at_height` for `--height`). The generator reads its `stage` for spikes (`Platform::spike`), up/down movers
(`Platform::vertical`/`base_y`/`prev_y`; landings use the swept surface, `crosses_moving`), ghost pads
(`Platform::ghost`), winged slimes and the stage pickups. The bubble is `render::invert` (a blend-mode material); the
title and bubble draw in `sprites::draw_shift`, the big line in `ruler::draw_stage_line`.

## Android
`cargo-quad-apk` (patched in `Containerfile.android` for edition 2024 `#[unsafe(no_mangle)]` and for
`System.loadLibrary` to name the packaged `lib<bin>.so`, not the last `package_name` segment) — JDK 17,
SDK 36, NDK 27.2. Package `dev.tinaotoge.oshihop`, minSdk 26, arm64/armv7/x86_64, portrait. Config lives in
`[package.metadata.android]` in `Cargo.toml`; `scripts/build-android.sh` is shared with CI, which caches the
debug keystore (`.android-keystore`) so pipeline APKs keep a stable signature.
Java additions to miniquad's MainActivity go through cargo-quad-apk's inject mechanism: `quad.toml` (crate root)
points at `android/main_activity_inject.java`, whose `//% IMPORTS`, `//% MAIN_ACTIVITY_BODY`, `//% MAIN_ACTIVITY_ON_CREATE`
sections are pasted into the generated activity. It hands the hardware volume keys back to the window (miniquad's
view swallowed them), forwards Android 16's back callback as `KeyCode::Back` (older versions send the key itself)
and holds `oshiShareJpeg`, the result-screen SHARE (MediaStore insert + chooser on the UI thread,
failures caught and toasted); `src/android_share.rs` only passes the JPEG over JNI.
Launcher icon: adaptive icon in `android/res` (`res`/`icon` in `[package.metadata.android]`), regenerated with
`./target/release/slop-doodlejump --volume 0 --icon-android android/res`; `--icon <png> [--size <px>]` renders a preview
(`src/render/app_icon.rs`).
TILT steering (`src/tilt.rs`) reads the NDK gravity sensor (raw accelerometer fallback) through
miniquad's `ndk-sys`, polled from the game thread while a run is live and switched off on pause/game over;
other targets report no sensor, so Settings shows TILT as unavailable there. Verified on a real device
(A142P, Android 16, 16 KB pages): boots to the title/settings screens over wireless adb.

## Git and CI
- Repo `github.com/Tina-otoge/oshi-hop-fifty-fifty` (private), branch `master`. The owner authorized pushing
  and running workflows. Never force-push.
- CI: manual `.github/workflows/build.yml` (`workflow_dispatch` with a commit and per-target toggles: Linux,
  Windows, macOS arm64/x64, Android). Build logic lives in `scripts/build-desktop.sh` and
  `scripts/build-android.sh` so the workflow stays thin.
- Owner notification: `scripts/send_to_owner.sh "<message>"` (Discord; credentials in the git-ignored
  `scripts/discord.json`).

## Web port (merged into master)
Status: builds, boots and passes the smoke tests on master (merged from `web-port`). Target wasm32-unknown-unknown, macroquad 0.4.16 / miniquad 0.4.11 / quad-snd 0.2.8.
- Link: Rust >= 1.96 no longer passes `--allow-undefined` on wasm and quad-snd 0.2.8 lacks `#[link(wasm_import_module = "env")]`,
  so build with `RUSTFLAGS="-C link-arg=--allow-undefined"` (verified, ~1.9 MB wasm before wasm-opt).
- Loader: `mq_js_bundle.js` from the locked macroquad-0.4.16 crate source (sha256 4bf663a4...b5ea0), not the github.io copy.
- Must gate: `Rng::from_time()` (SystemTime + process::id panic on wasm) -> `miniquad::date::now()`; save fs -> custom localStorage miniquad plugin
  with the same JSON + sanitize + `.bak` semantics; any runtime Custom MIDI folder scan -> hidden on web.
- Audio: WAV-in-memory works via decodeAudioData; audio.js resumes the AudioContext on first gesture. Render only SFX + menu BGM at startup on web, other BGMs lazily.
- Planned files: `Containerfile.web`, `scripts/build-web.sh`, `web/index.html`, `web/oshi_storage.js`, `make web` / `make web-serve`, CI `web` job, Playwright smoke test.

### Web port: layout and conventions
- Two variants of one wasm build, each its own Makefile target and CI job:
  - **web-online** (`make web-online`, CI job `web-online`, artifact `oshi-hop-web-online`): `dist/web-online/`, served over
    http (`make web-serve`). It fetches the `.wasm`, so opening its index.html from disk fails with a CORS error.
  - **web-offline** (`make web-offline`, CI job `web-offline`, artifact `oshi-hop-web-offline.zip`): `dist/web-offline/` and
    the zip, opened straight from disk (file://); the wasm is embedded and nothing is fetched.
  - `make web` builds both. Smoke tests: `make web-online-smoke`, `make web-offline-smoke`. CI inputs `web_online` / `web_offline`.
- Master owns the web build; there is no long-lived `web-port` worktree any more. Never touch the main checkout.
- All wasm-only Rust code is behind `#[cfg(target_arch = "wasm32")]`; native behavior must not change. Shared-file edits are small seams only
  (`src/rng.rs`, `src/save.rs`, `src/audio.rs`, one hook line in `src/app.rs` if needed). New wasm code lives in `src/web.rs` (declared in `src/lib.rs` under the cfg).
- `web/` (repo): `index.html`, `oshi_storage.js`, `oshi_download.js`, `oshi_clipboard.js`, `oshi_clock.js` (miniquad plugins). `dist/web-online/` (git-ignored output): `index.html`, `oshi-hop.wasm`, `mq_js_bundle.js`
  (copied from the locked macroquad-0.4.16 registry source, sha256 checked), `oshi_storage.js`, `oshi_download.js`, `oshi_clipboard.js`, `oshi_clock.js`.
- `Containerfile.web`: fedora:45, rustup stable minimal + clippy/rustfmt + target `wasm32-unknown-unknown`, `binaryen` (wasm-opt), python3,
  `ffmpeg-free` (build.rs transcodes recorded sources in `assets/bgm/`; without it they are silently skipped).
- `scripts/build-web.sh`: `RUSTFLAGS="-C link-arg=--allow-undefined" cargo build --release --locked --target wasm32-unknown-unknown`,
  `wasm-opt -Oz` when available, assemble dist/web-online, print sizes (raw and optimized). Runs both in the container and in CI.
- Makefile: `web-image`, `web` (build in web image, same volume/userns flags as PODMAN_RUN), `web-serve` (container serving dist/web-online on
  http://localhost:8080 with `python3 -m http.server`), `web-smoke` (Playwright container, see below).
- Smoke test: `scripts/web-smoke.mjs` run in `mcr.microsoft.com/playwright:v1.66.0-noble` with `--ipc=host` against the `make web-serve`-equivalent
  server started by the script itself; fails on console errors / "panicked"; writes screenshots to `.local/web-smoke/` (git-ignored). The browser
  runs `--mute-audio`, and `SMOKE_MOBILE=1` repeats the run in a 390x844 viewport.
- Save on web: localStorage key `oshi-hop/save.json`, corrupt data copied to `oshi-hop/save.json.bak`, then defaults. Same JSON as native.

### Web port: task list
- W1 build infra (Containerfile.web, build-web.sh, web/index.html, Makefile targets, .gitignore buildtest/) — done 7dd47c1 (wasm 2.14 MB raw, 1.83 MB -Oz)
- W2 platform seams (rng, save via localStorage plugin + web/oshi_storage.js, gate custom MIDI dir scan / data dir) — done 7210333
- W3 audio: on wasm `load_with` renders SFX + DEFAULT_BGM only; other BGMs rendered one at a time in a macroquad coroutine driven by
  the existing per-frame `AudioSystem::update()` (app.rs), requested-but-missing BGM starts when ready — done e8e28ac
- W4 input + page: `src/ui/play.rs` finger_events is the only `Touch::position` read; on wasm divide by `screen_dpi_scale()` (touches are
  physical px, mouse/screen_width are CSS px). index.html: `var register_plugin;` before the bundle (upstream quad_net block assigns an
  undeclared global under "use strict" -> page error). — done abece76
- W5 Playwright smoke test (`make web-online-smoke`, `scripts/web-smoke.mjs`) + screenshots. Any pageerror is a failure (W4 declares
  `register_plugin`); `web-lint` runs clippy for the wasm target in the web image. The old "page closed" was a run against the pre-W4 page,
  not reproducible on the current build (20+ runs, incl. capped memory / 16 MB /dev/shm); crash/close/disconnect events now name the phase.
  Save checks: settings change writes `oshi-hop/save.json`; a field edited from the page survives a reload and the next save, no `.bak`;
  corrupt `not json{` -> `.bak` copy + defaults with no errors. Pointer gestures are held ~120 ms because a Playwright `click()`/`tap()`
  can start and end between two 60 Hz polls and be invisible to the game. Desktop and mobile after-tap screenshots are compared by palette share. — done
- W6 CI `web` input + job in build.yml (build Containerfile.web image with docker, run build-web.sh, wasm clippy, upload `oshi-hop-web-online`, then run
  the desktop and mobile smoke tests in the Playwright image with `--ipc=host` and upload screenshots `if: always()`) — done 9a1b549, 0998df9
- W7 README section, PLAN status, merge into master — done 27451d7, 1041d9f
- W8 offline zip `make web-offline` -> `dist/oshi-hop-web-offline.zip` that runs from file:// (see "Web port: offline zip") — done ec9f54c
  (desktop 2.19 MB zip, 3.19 MB wasm base64-encoded; MQ bundle and `dist/web-online/` unchanged)
- W9 file:// smoke check of the unzipped package (`make web-offline-smoke`) — done 6fd23c1 (desktop and mobile PASS; a fetch on file:// is reported as a
  console error and a non-file request)
- W10 CI: build the zip in the `web` job, run the file:// smoke, upload the zip artifact; README + PLAN docs — done 7f7f67b, 1041d9f
  (CI file:// smoke is desktop only; CI docker runs as root, so files under dist/ and .local/ are root-owned on the runner)

### Web port: offline zip (file://)
Goal: unzip `dist/oshi-hop-web-offline.zip`, double-click `index.html`, the game runs. Browsers block `fetch()`/XHR on file://, and macroquad's
`load(url)` in `mq_js_bundle.js` always calls `fetch(url)` and prefers `WebAssembly.compileStreaming`, so the zip must fetch nothing.
- Every asset is already compiled into the wasm (`include_bytes!`/`include_str!`, build.rs-generated includes); the only runtime request of the
  served build is the `.wasm` itself. Keep it that way: no `load_file`/`load_texture`/`load_sound(path)` in `src/`.
- `dist/web-online/` (served over http) is unchanged. The zip is a separate variant assembled by `scripts/package-web.py` (python3 from the web image,
  stdlib only) from `dist/web-online/` into `dist/web-offline/`, then zipped to `dist/oshi-hop-web-offline.zip`:
  - `oshi-hop-wasm.js`: `window.OSHI_HOP_WASM_B64 = "<base64 of oshi-hop.wasm>";` loaded with a plain `<script src>` (works on file://).
  - `oshi_file_loader.js` (repo source `web/oshi_file_loader.js`, NOT copied into `dist/web-online/`): `load_inline()` decodes the base64 to bytes and
    replicates the bundle's `load()` after the fetch: `register_plugins(plugins)` before instantiate, `WebAssembly.compile(bytes)`,
    `add_missing_functions_stabs(module)`, `WebAssembly.instantiate(module, importObject)`, set `wasm_memory`/`wasm_exports`,
    `init_plugins(plugins)`, `exports.main()`, errors to `console.error`. The bundle stays byte-identical (sha256 pin). The bundle declares
    `wasm_memory`, `wasm_exports`, `importObject` and `plugins` as top-level `var` (classic script -> global properties), so the loader reads and
    assigns them directly; only the `version` const is lexical, and it is read-only here.
  - `index.html`: derived from `web/index.html` by replacing the single `<script>load("oshi-hop.wasm");</script>` line (the packager asserts
    it occurs exactly once) with the two script tags plus `<script>load_inline();</script>`.
  - Also `mq_js_bundle.js`, `oshi_storage.js`, `oshi_download.js`, `oshi_clipboard.js`, `oshi_clock.js`. No raw `.wasm` in the zip. All files sit under one top-level `oshi-hop-web-offline/` folder in the zip
    (so unzipping makes one folder); entries use a fixed timestamp so the zip is reproducible.
- `python3 scripts/package-web.py` (no args) is the whole interface: reads `dist/web-online/`, writes `dist/web-offline/` and `dist/oshi-hop-web-offline.zip`,
  fails if `dist/web-online/oshi-hop.wasm` is missing. Makefile `web-offline` depends on `web-online` and runs it in the web image.
- CI `web` job: after build-web.sh, run the packager in the same image, run the file:// smoke, upload the zip with
  `actions/upload-artifact@v7` `archive: false` (artifact is then named `oshi-hop-web-offline.zip`; `name` is ignored), `compression-level: 0`.
- Saves on file:// use localStorage too (Chromium and Firefox allow it; all file:// pages share one origin, acceptable).
- `make web-offline-smoke`: unzip with `python3 -m zipfile -e` into a fresh `.local/web-zip/`, run `scripts/web-smoke.mjs` with
  `SMOKE_URL=file:///work/.local/web-zip/oshi-hop-web-offline/index.html` and `SMOKE_OUT=/work/.local/web-smoke-file`,
  which skips the http server and additionally fails on any request whose URL is not `file:` or `data:`. Same muted browser, same checks.

### Web port: shared-code seams (keep this list current for the master architect)
- `src/rng.rs`: `Rng::from_time()` seeds from `miniquad::date::now()` on wasm.
- `src/save.rs`: load/save split into JSON string helpers; wasm reads/writes localStorage through `src/web.rs` (plugin `web/oshi_storage.js`).
- Custom MIDI dir scan / data dir: `cfg(not(target_arch = "wasm32"))`.
- `src/audio.rs`: wasm-only `web_bgm` module + `web` field; `play_bgm` now goes through `start_current_bgm()` (same native behavior,
  including the `--volume` master override); `update()` drives lazy BGM rendering on wasm only. The lazy job renders synth songs through
  `build_bgm` and recorded tracks through `build_recorded_bgm`, the same split `load_with` uses.
- `src/ui/play.rs`: touch positions divided by the DPI scale on wasm (W4).
- `src/shot.rs`: result-screen screenshot buttons (SAVE + COPY on PC/web, SHARE + COPY on Android), file `oshihop-{m}-{UTC timestamp}.jpg`.
  Desktop writes to the CWD; wasm downloads through `src/web.rs` `download()` (plugin `web/oshi_download.js`); COPY puts a PNG on the
  clipboard (arboard on desktop, `src/web.rs` `clipboard_copy()` + plugin `web/oshi_clipboard.js` on wasm — both plugins are copied
  into the offline zip); Android goes through `src/android_share.rs` -> `oshiShareJpeg` in `android/main_activity_inject.java`
  (MediaStore insert, then the ACTION_SEND chooser or, for COPY, `ClipData.newUri` on the clipboard; `WRITE_EXTERNAL_STORAGE`
  maxSdk 28). Timestamp: `SystemTime` natively, `miniquad::date::now()` on wasm.
- `src/clipboard.rs` / `src/web.rs`: save-code text goes through `oshi_clipboard_write_text`, `oshi_clipboard_read_start`
  and `oshi_clipboard_read_poll` (same `web/oshi_clipboard.js` plugin; `navigator.clipboard.readText` is async).


### Code naming (README names)
Game logic follows the README: `PlatformKind` is `Regular`, `Moving`, `BreakAfterUse` (was Ghost), `BreakImmediately` (bait/glass, was Breakable) and `Bumper` (was Zipline); `BunnySpring` (was `Spring`); `PowerUp`/`PowerUpKind`/`power_ups` (was Pickup) with `LastSpurt`, `StudentHalo` and `Shield`. Player-facing wording (popups, event labels, milestone and chat text, docs) uses the same README names; only render looks (`SketchPad`, `GhostPing`, `CopiumGlass`, `Zipline`, `HopBoo`), skin color fields and content ids keep their DESIGN art names.
