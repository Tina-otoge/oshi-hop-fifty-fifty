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
.PHONY: web-image web web-serve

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
	./target/release/slop-doodlejump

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
		-w /work $(IMAGE) ./target/release/slop-doodlejump

smoke: build
	$(PODMAN_RUN) $(IMAGE) ./target/release/slop-doodlejump --smoke

clean:
	rm -rf target

# --- Web (wasm32) ------------------------------------------------------------
# Output: dist/web/. `make web-serve` serves it on http://localhost:$(WEB_PORT)
# after `make web`.
WEB_IMAGE := slop-doodlejump-web
WEB_PORT  ?= 8080

web-image:
	$(PODMAN) build -t $(WEB_IMAGE) -f Containerfile.web .

web: web-image
	$(PODMAN_RUN) $(WEB_IMAGE) ./scripts/build-web.sh

web-serve:
	$(PODMAN) run --rm -it -p $(WEB_PORT):8080 -v $(PWD)/dist/web:/srv:ro,z -w /srv $(WEB_IMAGE) python3 -m http.server 8080
	@echo "Serving dist/web on http://localhost:$(WEB_PORT)/"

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
