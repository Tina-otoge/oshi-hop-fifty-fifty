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
make web-online   # dist/web-online: needs an http server (make web-serve)
make web-offline  # dist/web-offline + dist/oshi-hop-web-offline.zip: open index.html from disk
make web          # both
```
