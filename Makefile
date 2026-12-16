# slop-doodlejump build/dev wrappers. All builds run in podman; nothing is
# installed on the host. The container is rootless with --userns=keep-id, so
# files created in target/ are owned by the host user.
#
# Layout choice: the cargo *registry* is a named volume (slopdj-cargo) mounted
# at /usr/local/cargo/registry, and CARGO_HOME stays /usr/local/cargo so the
# toolchain dirs (which are world-writable in the image) are used. target/
# stays in the project dir so the binary appears on the host.

IMAGE      := slop-doodlejump-dev
CARGO_VOL  := slopdj-cargo
PODMAN     ?= podman
PWD        := $(CURDIR)

PODMAN_RUN := $(PODMAN) run --rm --userns=keep-id \
	-v $(PWD):/work:z \
	-v $(CARGO_VOL):/usr/local/cargo/registry:z \
	-e CARGO_HOME=/usr/local/cargo \
	-w /work

.PHONY: image build test lint fmt run run-container smoke clean
.PHONY: web-image web web-online web-offline web-lint web-serve web-online-smoke web-offline-smoke

image:
	$(PODMAN) build -t $(IMAGE) -f Containerfile .

build: image
	$(PODMAN_RUN) $(IMAGE) cargo build --release

test: image
	$(PODMAN_RUN) $(IMAGE) cargo test

lint: image
	$(PODMAN_RUN) $(IMAGE) cargo clippy --all-targets -- -D warnings
	$(PODMAN_RUN) $(IMAGE) cargo fmt --check

fmt: image
	$(PODMAN_RUN) $(IMAGE) cargo fmt

run: build
	./target/release/slop-doodlejump $(if $(VOLUME),--volume $(VOLUME))

run-container: build
	$(PODMAN) run --rm --userns=keep-id \
		--security-opt label=disable \
		-v $(PWD):/work:z \
		-v $(CARGO_VOL):/usr/local/cargo/registry:z \
		-e CARGO_HOME=/usr/local/cargo \
		-e DISPLAY=$(DISPLAY) \
		-v /tmp/.X11-unix:/tmp/.X11-unix \
		-v $(XAUTHORITY):/tmp/.Xauthority:ro \
		-e XAUTHORITY=/tmp/.Xauthority \
		-v $(XDG_RUNTIME_DIR)/pulse/native:/tmp/pulse-native \
		-e PULSE_SERVER=unix:/tmp/pulse-native \
		--device /dev/dri \
		-w /work $(IMAGE) ./target/release/slop-doodlejump $(if $(VOLUME),--volume $(VOLUME))

smoke: build
	$(PODMAN_RUN) $(IMAGE) ./target/release/slop-doodlejump --test-music-render

clean:
	rm -rf target

# --- Web (wasm32) ------------------------------------------------------------
# Two variants of one wasm build:
# - web-online:  dist/web-online/, served over http (`make web-serve` on
#   http://localhost:$(WEB_PORT)). Loads the .wasm with fetch().
# - web-offline: dist/web-offline/ and dist/oshi-hop-web-offline.zip, opened
#   straight from disk (file://); the wasm is embedded, nothing is fetched.
# `make web` builds both.
WEB_IMAGE        := slop-doodlejump-web
WEB_PORT         ?= 8080
WEB_SMOKE_IMAGE  := mcr.microsoft.com/playwright:v1.66.0-noble
WEB_SMOKE_PW_DIR := /tmp/playwright-pw

web-image:
	$(PODMAN) build -t $(WEB_IMAGE) -f Containerfile.web .

web: web-offline

web-online: web-image
	$(PODMAN_RUN) $(WEB_IMAGE) ./scripts/build-web.sh

web-offline: web-online
	$(PODMAN_RUN) $(WEB_IMAGE) python3 scripts/package-web.py

# Clippy for the wasm32 target (the native `lint` target never compiles the
# cfg(wasm32) code). Same linker flag as the build: quad-snd 0.2.8's extern
# block lacks #[link(wasm_import_module = "env")].
web-lint: web-image
	$(PODMAN_RUN) -e RUSTFLAGS="-C link-arg=--allow-undefined" \
		$(WEB_IMAGE) cargo clippy --target wasm32-unknown-unknown --lib --bins -- -D warnings

web-serve:
	$(PODMAN) run --rm -it -p $(WEB_PORT):8080 -v $(PWD)/dist/web-online:/srv:ro,z -w /srv $(WEB_IMAGE) python3 -m http.server 8080
	@echo "Serving dist/web-online on http://localhost:$(WEB_PORT)/"

# Runs scripts/web-smoke.mjs in the Playwright image against dist/web-online
# (build it first with `make web-online`). The image ships the browsers but not
# the playwright node module, so it is installed into the ephemeral container's /tmp.
web-online-smoke:
	@test -f dist/web-online/oshi-hop.wasm || { echo "error: dist/web-online/oshi-hop.wasm is missing; run 'make web-online' first" >&2; exit 1; }
	$(PODMAN) run --rm --userns=keep-id --ipc=host \
		-v $(PWD):/work:z \
		-w /work \
		-e NODE_PATH=$(WEB_SMOKE_PW_DIR)/node_modules \
		-e SMOKE_MOBILE \
		-e SMOKE_VIEWPORT \
		-e SMOKE_OUT \
		$(WEB_SMOKE_IMAGE) bash -c 'npm i --no-save --prefix $(WEB_SMOKE_PW_DIR) playwright@1.66.0 >/dev/null && exec node scripts/web-smoke.mjs'

# Unzips the offline package as a player would and runs the smoke test against
# file:///work/.local/web-zip/oshi-hop-web-offline/index.html.
web-offline-smoke: web-offline
	rm -rf .local/web-zip
	mkdir -p .local/web-zip
	$(PODMAN_RUN) $(WEB_IMAGE) python3 -m zipfile -e dist/oshi-hop-web-offline.zip .local/web-zip
	$(PODMAN) run --rm --userns=keep-id --ipc=host \
		-v $(PWD):/work:z \
		-w /work \
		-e NODE_PATH=$(WEB_SMOKE_PW_DIR)/node_modules \
		-e SMOKE_MOBILE \
		-e SMOKE_VIEWPORT \
		-e SMOKE_OUT=$(or $(SMOKE_OUT),/work/.local/web-smoke-file) \
		-e SMOKE_URL=file:///work/.local/web-zip/oshi-hop-web-offline/index.html \
		$(WEB_SMOKE_IMAGE) bash -c 'npm i --no-save --prefix $(WEB_SMOKE_PW_DIR) playwright@1.66.0 >/dev/null && exec node scripts/web-smoke.mjs'

# --- Android (APK) -----------------------------------------------------------
# Separate image with JDK 17, Android SDK/NDK, Rust android targets and
# cargo-quad-apk. Output: android/dist/oshi-hop.apk. Pass script flags via
# ANDROID_ARGS, e.g. make android ANDROID_ARGS="--crate ." for the root crate.
ANDROID_IMAGE      := slop-doodlejump-android
ANDROID_CARGO_VOL  := slopdj-android-cargo
ANDROID_HOME_VOL   := slopdj-android-home
ANDROID_ARGS       ?=

.PHONY: android-image android

android-image:
	$(PODMAN) build -t $(ANDROID_IMAGE) -f Containerfile.android .

android: android-image
	$(PODMAN) run --rm --userns=keep-id \
		-v $(PWD):/work:z \
		-v $(ANDROID_CARGO_VOL):/usr/local/cargo/registry:z \
		-v $(ANDROID_HOME_VOL):/home/builder:z \
		-w /work $(ANDROID_IMAGE) ./scripts/build-android.sh $(ANDROID_ARGS)
