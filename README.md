# slop-doodlejump

A Doodle Jump-style vertical jumper in Rust + SFML.

## Build & run

```
make image        # build the podman dev image
make build        # release build in container -> target/release/slop-doodlejump
make lint         # clippy (-D warnings) + rustfmt check
make test         # cargo test
make run          # run the built binary on the host
make run-container  # run inside the container (X11/pulse passthrough)
make smoke        # headless smoke test
make web          # wasm build into dist/web (serve with make web-serve)
make web-zip      # dist/oshi-hop-web.zip: unzip and open oshi-hop-web/index.html from disk
```
