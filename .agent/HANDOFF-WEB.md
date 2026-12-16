# HANDOFF: web port (wasm32) of OSHI HOP: 50/50

Do not commit this file.

## Where
- Worktree: `/home/tina/Projects/slop-doodlejump/.claude/worktrees/agent-af3dfb95df5a551a3`
- Branch: `web-port` (renamed from `worktree-agent-af3dfb95df5a551a3`), pushed to origin.
- Base: master at `f0f6d79` ("Show locked characters at full look in character select").
  The only commit on the branch adds the "Web port" section to `.agent/PLAN.md`; run `git log --oneline master..web-port` to check.
- Uncommitted state: only this file.
- Main checkout `/home/tina/Projects/slop-doodlejump` is used by ANOTHER architect working on master
  (gameplay, UI, MIDI, backgrounds, 30 new characters, icons). Never touch it, never push to master.

## Status
Research only. NO code has been written or built yet for the web port. Nothing below is verified in a browser.
Verified by the research scout (real container builds, not committed):
- `cargo build --release --target wasm32-unknown-unknown --locked` in the `slop-doodlejump-dev` image
  FAILS to link: `undefined symbol: audio_init, audio_add_buffer, ...`. Cause: Rust >= 1.96 stopped passing
  `--allow-undefined` to wasm lld (rust-lang/rust PR 149868), and quad-snd 0.2.8's `web_snd.rs` extern block lacks
  `#[link(wasm_import_module = "env")]`. Fix verified: `RUSTFLAGS="-C link-arg=--allow-undefined"` gives a
  1,865,352-byte wasm (before wasm-opt) whose 114 `env` imports all exist in mq_js_bundle.js.
- The dev image (Rust 1.100.1) does not have the wasm32 target installed (`rustup target add wasm32-unknown-unknown` needed).
- `std::time::SystemTime::now()`, `Instant::now()` and `std::process::id()` panic on wasm32-unknown-unknown
  (run in Node). `src/rng.rs` `Rng::from_time()` uses SystemTime + process::id and is called from `Ctx::new`
  (`src/ui.rs` ~87), so the game panics at startup on web until that is gated.
- Other deps (midly with rayon, image/png, serde_json) compile for wasm; rayon falls back to single-threaded.

## Pinned facts
- macroquad 0.4.16, miniquad 0.4.11, quad-snd 0.2.8 (Cargo.lock).
- JS loader: macroquad's `js/mq_js_bundle.js` (gl.js + quad-snd audio.js + sapp_jsutils + quad_net), 37,407 bytes,
  sha256 `4bf663a44a06c113bed92e0596c58139cd9db7f0d67ef2cc49ca06016e0b5ea0`. Copy it from the cargo registry source of the locked crate
  (`$CARGO_HOME/registry/src/*/macroquad-0.4.16/js/mq_js_bundle.js`) or from
  `https://raw.githubusercontent.com/not-fl3/macroquad/5e9b5ca912ac65962c05c0da842a4a70eaae34b9/js/mq_js_bundle.js`
  (the commit in the crate's .cargo_vcs_info.json). There is no 0.4.16 git tag, and the github.io hosted copy is older/different: do not use it.
- Plugin API: `miniquad_add_plugin({name, version, register_plugin(importObject), on_init})`; Rust side
  `#[link(wasm_import_module = "env")] unsafe extern "C" { ... }` plus `#[unsafe(no_mangle)] extern "C" fn <name>_crate_version() -> u32`.
- Playwright image: `mcr.microsoft.com/playwright:v1.66.0-noble` (Chromium included). Python variant: `mcr.microsoft.com/playwright/python:v1.66.0-noble`.
- binaryen: Fedora 45 `dnf install binaryen` (130), Debian trixie apt (120).
- GitHub Actions latest stable: actions/checkout v7.0.1, actions/upload-artifact v7.0.2 (workflow already uses `@v7`). Re-check the READMEs before editing the workflow.

## Decisions made (not implemented yet)
- Build: new `Containerfile.web` (fedora:45 like the dev image, rustup stable + `wasm32-unknown-unknown` + binaryen),
  `scripts/build-web.sh` (cargo build with `RUSTFLAGS="-C link-arg=--allow-undefined"` and the wasm target, `wasm-opt -Oz` if present,
  assemble `dist/web/{index.html, oshi-hop.wasm, mq_js_bundle.js, oshi_storage.js}`, print the wasm size), `make web-image`, `make web`, `make web-serve`
  (a container serving dist/web on localhost, e.g. `python3 -m http.server`, which sends `application/wasm`).
  Keep `index.html` and the storage plugin JS in a `web/` folder in the repo.
  Optionally a `[profile.release-web]` (inherits release, opt-level "z" or "s", lto, codegen-units 1, panic abort only if it doesn't break anything); compare sizes.
- Storage: a tiny custom miniquad plugin (`web/oshi_storage.js`, localStorage get/set), NOT quad-storage (its JS plugin
  version mismatches the published 0.1.3 crate and it needs globals the mq bundle no longer exposes).
  Seam in `src/save.rs`: split `SaveData::load/save` into pure `from_json_str(&str) -> SaveData` (same sanitize, defaults on corrupt)
  and `to_json() -> String`; native keeps the fs path + `.bak` rename; a `#[cfg(target_arch = "wasm32")]` module (e.g. `src/web.rs` or `src/save/web_storage.rs`)
  reads/writes the key `oshi-hop/save.json` and on corrupt data copies it to `oshi-hop/save.json.bak` then uses defaults.
  `Ctx.save_path` can stay a `PathBuf` (used as the key on web) to avoid touching UI files.
- Time/RNG: `Rng::from_time()` under `cfg(target_arch = "wasm32")` seeds from `macroquad::miniquad::date::now()` (Date.now). Tiny cfg seam only.
- Audio: macroquad web `load_sound_from_bytes` (async; it yields frames while `decodeAudioData` runs) accepts the existing WAV encoding (`src/audio/wav.rs`), so no format change.
  audio.js already resumes the AudioContext on the first touchstart/touchend/mousedown/keydown, so the title-screen first tap unlocks audio.
  Startup cost: `AudioSystem::load()` renders all 18 SFX + 7 songs (about 107 s of audio, ~9 MiB PCM) synchronously before the menu;
  on web this is a multi-second freeze. Plan: on wasm, render SFX + the equipped menu BGM at startup, render the other BGMs lazily on first play
  (or one per frame in the background after the title is up). Keep this behind a cfg in `src/audio.rs`, do not restructure it.
  Watch out: if `decodeAudioData` fails, macroquad's load loop spins forever (no error). Check the console in the smoke test.
  Verify with the smoke test that `play_menu_bgm` at the title (before any gesture) does not error and music starts after the first tap.
- MIDI: at research time the tree had only the parser (`src/audio/midi.rs`); bundled `assets/midi` + build.rs and the runtime Custom MIDI folder scan
  were not implemented yet. Master's architect is building them. After merging origin/master: bundled tracks (include_bytes/build.rs) should just work;
  gate any `read_dir`/data-dir scan with `#[cfg(not(target_arch = "wasm32"))]` and hide the Custom MIDI section/empty-state on web.
  File-picker import into localStorage is optional, later.
- Canvas: index.html with full-window canvas `#glcanvas` (tabindex 1), CSS `touch-action: none; user-select: none; overscroll-behavior: none`,
  `<meta name="viewport" content="width=device-width, initial-scale=1, maximum-scale=1, user-scalable=no">`, dark background `#0B0A12`.
  `high_dpi: true` already set in `window_conf()`; on web, window size/fullscreen in Conf are ignored and the canvas CSS size rules.
  Existing letterbox (`src/render.rs` letterbox_viewport / logical_camera) handles resize.
  Touch HUD: `Ctx::touch_hud_visible()` auto mode = `cfg!(target_os = "android") || touch_seen`; on web `touch_seen` flips on the first touch, which is fine.
- Suspected bug to verify: macroquad `mouse_position()` is divided by dpi_scale but `Touch::position` is NOT, while `screen_to_logical`
  works in logical (screen_width) px. With high_dpi and devicePixelRatio > 1 (all phones), touch coordinates may be off by the DPR.
  Check `src/ui/play.rs` and `src/ui/input.rs`; if confirmed, divide touch positions by `miniquad::window::dpi_scale()` in one helper.
  This also affects Android, so tell the master architect (it's a shared fix), or do it as a small separate commit.
- main.rs: the desktop `fn main` + `Window::from_config` path should work on wasm (args are empty). Gate `--shot-screen`/`--gallery` code only if it fails to compile.

## Remaining steps (from the original brief)
1. `git fetch && git merge origin/master` into web-port first (master moves fast), keep master's behavior on conflicts.
2. Implement the seams above (rng, save storage, audio lazy BGMs, MIDI gating), keep them additive `cfg(target_arch = "wasm32")`.
3. `make web` producing dist/web/; report the .wasm size (with and without wasm-opt).
4. Headless smoke test in a container: Playwright Chromium serves dist/web, loads the page, waits, fails on console errors or "panicked",
   captures a screenshot to a scratch dir; also simulate a click and check no errors after audio unlock. Look at the screenshot yourself.
   Measure the load time (navigation to first frame of the title screen).
5. `make test` and `make lint` still pass natively (lint should also run clippy for `--target wasm32-unknown-unknown` if cheap).
6. CI: add a `web` input + job to `.github/workflows/build.yml` that builds dist/web (in the Containerfile.web image or with dtolnay/rust-toolchain + targets wasm32 + apt binaryen)
   and uploads it as artifact `oshi-hop-web` with `if-no-files-found: error`. Read the actions' READMEs for latest versions first.
   Run the workflow on the web-port branch (`commit` input = branch head SHA) and confirm it passes.
7. Add/update the "Web port" section in `.agent/PLAN.md` with status. README: how to build/serve locally.
8. Do NOT publish anywhere (GitHub Pages, itch.io, ...) without the user's confirmation; the repo is private. List hosting options in the report
   (GitHub Pages needs public repo or paid plan, itch.io HTML5 zip upload, Cloudflare Pages / Netlify static, any static server; all need `application/wasm` MIME).
9. When green, push web-port and open a PR to master; the PR body ends with "🤖 Generated with [Claude Code](https://claude.com/claude-code)".

## Rules
- Builds run in containers only (podman, rootless, `--userns=keep-id`); never install toolchains on the host.
- Coordinate with master's architect: minimal additive changes to shared game code (cfg modules, small seams), no refactors of gameplay/UI files.
- Commit messages end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Never commit scripts/discord.json, .local/, dist/, target/, android/dist, scratch dirs, or this handoff file.
- Code comments only for non-obvious context (why, upstream bugs like the quad-snd link attribute). No text characters as icons, no franchise names in user-facing text.
- Report honestly what is verified (headless screenshot, CI run) and what isn't (real mobile browsers, iOS Safari audio).
