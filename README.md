# OSHI HOP: 50/50

<small>aka slop-doodlejump.</small>

![game logo](.github/readme/logo.png)

An anime and vtubers themed Doodle Jump clone with gacha and cosmetics to
unlock.

The greater your gameplay, the more viewers come and stream and leave comments
and superchats. Use your streamer money to gacha more characters, accessories,
and BGMs!

## Motivation

This project started because I wanted to play with the idea of making an AI
agent team with each its dedicated role. Dev lead and designer agent write
specs and hand small scoped tasks to workers agents. The goal was to see if I
could have a workflow to "vibecode" but at a low cost. Lead agents run on big
models (Claude Opus, Gemini Neon) and worker agents run on cheap models
(DeepSeek, Mistral Large).

After implementing this setup, I sit in front of my IDE and thought to myself
"what's a simple enough project I can try to see if this works as intended".
First thing that came to mind was Doodle Jump.

After iterating a bit, I grew attached to the game and decided to polish it.
I was still not giving much thought to the code itself, fully embracing the
"blackbox" way of working with AI-driven development, but I still did a lot of
back and forths working on the game design itself to make it something I can
call fun and my own vision.

## AI-use disclosure

Almost all code is AI-generated. Default tracks are AI-generated midi files
(clearly labeled "AI generated" in-game). All sprites are drawn from code using
geometry.

Anime/Game tracks are MIDI files from onlinesequencer.net. Credit to the
original author can be found in each track INI file in `./assets/bgm/`.

## Build & run

```bash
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


## License

MIT.
