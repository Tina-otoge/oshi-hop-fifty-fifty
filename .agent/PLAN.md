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
- Targets: Linux, Windows, macOS, Android, and a wasm32 port on the `web-port` branch.

## Stack
- Rust edition 2024, stable toolchain inside the image.
- `macroquad 0.4` (with `audio`) for window, drawing, input and sound on every target.
- `midly` for MIDI import, `serde` + `serde_json` for the save file. In-house xorshift RNG.

## Commands
- `make build` / `make test` / `make lint` (clippy `--all-targets -D warnings` + `fmt --check`) /
  `make fmt` / `make smoke` (headless sim, no window) / `make run` (host).
- Android: `make android-image && make android ANDROID_ARGS="--crate ."` → `android/dist/oshi-hop.apk`.
- Screenshot QA (host binary, after `make build`):
  - `--shot-screen <screen> <png>` with a screen from `app::SHOT_SCREENS`; optional `--skin <id>`,
    `--background <id>`, `--height <m>`.
  - `--gallery-shot <png>` with `--page n`, `--height h`, `--skin n`, `--shatter t`, `--flip`.
  - `--gallery` opens the gallery interactively. `--force-unlock` unlocks everything for the session only.
  - View at most ~10 screenshots per task: agents have died from reading too many images.

## Layout
Module roots use `foo.rs` + `foo/sub.rs`, never `foo/mod.rs`. `src/lib.rs` declares the modules,
`src/main.rs` is a thin binary (arg parsing, window config).

| Module | Contents |
|---|---|
| `app.rs` | Screen state machine, fixed 60 Hz timestep, input mapping, shot mode |
| `content.rs`, `content/` | Static item/character/achievement tables; `copy.rs` (all player-facing strings and chat pools), `tracks.rs` (BGM registry: built-in + bundled + custom MIDI), `backgrounds.rs` |
| `economy.rs` | Banners, pulls, pity, 50/50, run payout, achievements (pure) |
| `save.rs` | `SaveData` (serde, `#[serde(default)]`), atomic write, data/MIDI dirs |
| `game.rs`, `game/` | Run simulation: player, platforms + generator, entities, events, danmaku chat, HUD, particles |
| `audio.rs`, `audio/` | Synth, built-in songs, SFX, WAV encoding, MIDI importer |
| `render.rs`, `render/` | Palette, shapes/sketch helpers, characters, hats, cosmetics, backgrounds, platforms, drawn icons, logo, QA gallery |
| `ui.rs`, `ui/` | Screens (title, main menu, char select, gacha, wardrobe, jukebox, achievements, settings, play) and widgets |

## Conventions
- Logical resolution 480x800, letterboxed through `Camera2D` on resize.
- Pure logic (physics, generator, economy, synth, MIDI, content) has no macroquad types and is unit-tested
  in `#[cfg(test)] mod tests` inside the module, so tests run without a display.
- Content ids are snake_case `&'static str`. The save stores ids, never indices, and ids never change once
  shipped, even when the display name does. Old saves must keep loading.
- Corrupt save → renamed to `save.json.bak` and the game starts fresh; never crash.
- Platform-specific code (filesystem, JNI, `Instant`, threads, audio buffer creation) stays behind small
  functions so the `web-port` branch can merge master with `cfg(wasm32)` seams.
- No per-frame allocation-heavy drawing (Android). Static background layers are cached as prebuilt `Mesh`
  vertex lists; no render targets.
- Icons are drawn (`render/icons.rs`: `fn name(c: Vec2, size: f32, color: Color)`, 2 px ink outline) and
  used through `widgets::icon_button`. B/A/S letters inside a drawn rank badge and `+N` number gains are
  fine.

## Save and data paths
- Save: env `OSHI_HOP_SAVE`, else `data_dir()/save.json`. Desktop `data_dir()` =
  `$XDG_DATA_HOME/oshi-hop` or `~/.local/share/oshi-hop`. Android = `Context.getFilesDir()` via JNI
  (fallback `/data/data/dev.tinaotoge.oshihop/files`).
- Custom MIDI: env `OSHI_HOP_MIDI_DIR`, else `data_dir()/midi/`.

## MIDI pipeline
UX in DESIGN §14.
- `build.rs` embeds every `assets/midi/*.mid` and its optional same-stem `<stem>.ini` sidecar. A missing
  file never fails the build.
- Sidecar keys (all optional, `src/content/ini.rs` parses them): `id`, `title`, `description` (Jukebox
  mood line), `credits`, `icon` (`music_note|heart|shield|sparkle|check`), `unlock`
  (`gacha|default|<achievement id>`), `order` (Jukebox order among bundled tracks, then file name),
  `bpm_scale`, `channel.<0-15> = <preset>`, `loop_start`/`loop_end` (MIDI ticks), `start_bar`.
  Unknown keys warn and are ignored.
  - Bundled tracks only add rows; they never replace a built-in BGM slot. A file that is missing or fails
    to parse is hidden from Jukebox and gacha.
- Runtime custom files in the MIDI dir are always owned, never in gacha. Optional same-name `.ini`
  sidecar (`title`, `description`, `credits`, `icon`; other keys ignored). Tracks load once at startup,
  with no rescan.
- Limits: file ≤ 1 MiB, loop body ≤ 300 s (`midi::MAX_LOOP_SECONDS`), ≤ 32 custom files, 40 min total
  rendered audio. Files over a limit show as broken rows.
- Import: ticks quantized to 16th steps, first tempo only, reduced to NES-style roles (skyline lead, bass,
  one ≤ 2-note harmony, ch 10 drums → noise kit). Sidecar `channel.N` overrides win.
- Loop markers: `loopStart`/`loopEnd` marker or cue events (or sidecar ticks) play the intro once, then
  loop the body. Playback uses two sounds (intro one-shot, looped body) switched from `audio::update()`.
- Music policy: built-in BGMs are original. Third-party arrangements only come in as MIDI files the owner
  supplies. Agents never transcribe, compose from memory or download songs. Tests use generated MIDI only.

## Android
`cargo-quad-apk` (patched for edition 2024) in `Containerfile.android` (JDK 17, SDK 36, NDK 27.2). Package
`dev.tinaotoge.oshihop`, minSdk 26, arm64/armv7/x86_64, portrait. Config lives in `[package.metadata.android]`
in `Cargo.toml`; `scripts/build-android.sh` is shared with CI. Device runtime has not been verified on an
emulator yet.

## Git and CI
- Repo `github.com/Tina-otoge/oshi-hop-fifty-fifty` (private), branch `master`. The owner authorized pushing
  and running workflows. Never force-push.
- CI: manual `.github/workflows/build.yml` (`workflow_dispatch` with a commit and per-target toggles: Linux,
  Windows, macOS arm64/x64, Android). Build logic lives in `scripts/build-desktop.sh` and
  `scripts/build-android.sh` so the workflow stays thin.
- Owner notification: `scripts/send_to_owner.sh "<message>"` (Discord; credentials in the git-ignored
  `scripts/discord.json`).

## Web port (branch `web-port`)
Status: builds and boots in headless Chromium; see the task list below. Target wasm32-unknown-unknown, macroquad 0.4.16 / miniquad 0.4.11 / quad-snd 0.2.8.
- Link: Rust >= 1.96 no longer passes `--allow-undefined` on wasm and quad-snd 0.2.8 lacks `#[link(wasm_import_module = "env")]`,
  so build with `RUSTFLAGS="-C link-arg=--allow-undefined"` (verified, ~1.9 MB wasm before wasm-opt).
- Loader: `mq_js_bundle.js` from the locked macroquad-0.4.16 crate source (sha256 4bf663a4...b5ea0), not the github.io copy.
- Must gate: `Rng::from_time()` (SystemTime + process::id panic on wasm) -> `miniquad::date::now()`; save fs -> custom localStorage miniquad plugin
  with the same JSON + sanitize + `.bak` semantics; any runtime Custom MIDI folder scan -> hidden on web.
- Audio: WAV-in-memory works via decodeAudioData; audio.js resumes the AudioContext on first gesture. Render only SFX + menu BGM at startup on web, other BGMs lazily.
- Planned files: `Containerfile.web`, `scripts/build-web.sh`, `web/index.html`, `web/oshi_storage.js`, `make web` / `make web-serve`, CI `web` job, Playwright smoke test.

### Web port: layout and conventions
- Worktree `/home/tina/Projects/slop-doodlejump/.claude/worktrees/agent-af3dfb95df5a551a3`, branch `web-port`. Never touch the main checkout.
- All wasm-only Rust code is behind `#[cfg(target_arch = "wasm32")]`; native behavior must not change. Shared-file edits are small seams only
  (`src/rng.rs`, `src/save.rs`, `src/audio.rs`, one hook line in `src/app.rs` if needed). New wasm code lives in `src/web.rs` (declared in `src/lib.rs` under the cfg).
- `web/` (repo): `index.html`, `oshi_storage.js` (miniquad plugin). `dist/web/` (git-ignored output): `index.html`, `oshi-hop.wasm`, `mq_js_bundle.js`
  (copied from the locked macroquad-0.4.16 registry source, sha256 checked), `oshi_storage.js`.
- `Containerfile.web`: fedora:45, rustup stable minimal + clippy/rustfmt + target `wasm32-unknown-unknown`, `binaryen` (wasm-opt), python3.
- `scripts/build-web.sh`: `RUSTFLAGS="-C link-arg=--allow-undefined" cargo build --release --locked --target wasm32-unknown-unknown`,
  `wasm-opt -Oz` when available, assemble dist/web, print sizes (raw and optimized). Runs both in the container and in CI.
- Makefile: `web-image`, `web` (build in web image, same volume/userns flags as PODMAN_RUN), `web-serve` (container serving dist/web on
  http://localhost:8080 with `python3 -m http.server`), `web-smoke` (Playwright container, see below).
- Smoke test: `scripts/web-smoke.mjs` run in `mcr.microsoft.com/playwright:v1.66.0-noble` with `--network host` against `make web-serve`-equivalent
  server started by the script itself; fails on console errors / "panicked"; writes screenshots to `.local/web-smoke/` (git-ignored).
- Save on web: localStorage key `oshi-hop/save.json`, corrupt data copied to `oshi-hop/save.json.bak`, then defaults. Same JSON as native.

### Web port: task list
- W1 build infra (Containerfile.web, build-web.sh, web/index.html, Makefile targets, .gitignore buildtest/) — done 7dd47c1 (wasm 2.14 MB raw, 1.83 MB -Oz)
- W2 platform seams (rng, save via localStorage plugin + web/oshi_storage.js, gate custom MIDI dir scan / data dir) — done 7210333
- W3 audio: on wasm `load_with` renders SFX + DEFAULT_BGM only; other BGMs rendered one at a time in a macroquad coroutine driven by
  the existing per-frame `AudioSystem::update()` (app.rs), requested-but-missing BGM starts when ready — done e8e28ac
- W4 input + page: `src/ui/play.rs` finger_events is the only `Touch::position` read; on wasm divide by `screen_dpi_scale()` (touches are
  physical px, mouse/screen_width are CSS px). index.html: `var register_plugin;` before the bundle (upstream quad_net block assigns an
  undeclared global under "use strict" -> page error). — done abece76
- W5 Playwright smoke test (`make web-smoke`, `scripts/web-smoke.mjs`) + screenshots. Any pageerror is a failure (W4 declares
  `register_plugin`); `web-lint` runs clippy for the wasm target in the web image. The old "page closed" was a run against the pre-W4 page,
  not reproducible on the current build (20+ runs, incl. capped memory / 16 MB /dev/shm); crash/close/disconnect events now name the phase.
  Save checks: settings change writes `oshi-hop/save.json`; a field edited from the page survives a reload and the next save, no `.bak`;
  corrupt `not json{` -> `.bak` copy + defaults with no errors. Pointer gestures are held ~120 ms because a Playwright `click()`/`tap()`
  can start and end between two 60 Hz polls and be invisible to the game. Desktop and mobile after-tap screenshots are compared by palette share. — done
- W6 CI `web` input + job in build.yml (build Containerfile.web image with docker, run build-web.sh, upload `oshi-hop-web`, then run the
  smoke test in the Playwright image and upload screenshots `if: always()`), run it on web-port — todo
- W7 README section, PLAN status, PR — todo

### Web port: shared-code seams (keep this list current for the master architect)
- `src/rng.rs`: `Rng::from_time()` seeds from `miniquad::date::now()` on wasm.
- `src/save.rs`: load/save split into JSON string helpers; wasm reads/writes localStorage through `src/web.rs` (plugin `web/oshi_storage.js`).
- Custom MIDI dir scan / data dir: `cfg(not(target_arch = "wasm32"))`.
- `src/audio.rs`: wasm-only `web_bgm` module + `web` field; `play_bgm` now goes through `start_current_bgm()` (same native behavior);
  `update()` drives lazy BGM rendering on wasm only. Adapt to master's intro+loop playback when it lands.
- `src/ui/play.rs`: touch positions divided by the DPI scale on wasm (W4).

