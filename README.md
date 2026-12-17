# OSHI HOP: 50/50

<small>aka slop-doodlejump.</small>

![game logo](.github/readme/logo.png)

An anime and vtubers themed Doodle Jump clone with gacha and cosmetics to
unlock.

The greater your gameplay, the more viewers come in your stream and leave
comments and superchats. Use your streamer money to gacha more characters,
accessories, and BGMs!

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

Almost all code is AI-generated. Default tracks are AI-generated synthesizer
notes data built in the code (clearly labeled "AI generated" in-game). All
sprites are drawn from code using geometry.

Anime/Game tracks are MIDI files from onlinesequencer.net. Credit to the
original author can be found in each track INI file in `./assets/bgm/`.

This README is not written by an LLM, mind you. I believe that text that is
intended to be read by other humans should never be written by an LLM.

## Features

- Platforms:
  - Regular
  - Moving
  - Break after use
  - Break immediately (bait platforms)
  - Bumper
- Entities:
  - Bunny spring (one-time jump boost)
  - Slime (static enemy)
  - Cloud (moving enemy)
- Power ups:
  - Student Halo (fly up)
  - Last Spurt boot (fly up but longer)
  - Shield (absorbs 1 hit)
- Random events:
  - Dangerous sections with many enemies
  - Skillful platforming across moving platforms
  - Master warping around the screen to pass a seemingly impossible jump section
  - Test your reaction time, survive a challenge of only breaking platforms
  - Spam of Bunny springs
  - Stream raid! Many chatters incoming!
  - Money rush! Everybody is sending superchats??
  - Power-ups spam
- Collectibles:
  - 22 parody characters from popular games and anime to gacha
  - Accessories for your character, hat, ribbons, to gacha or unlock
  - Game backgrounds, BGM tracks, character trails, and platform skins to gacha
    or unlock
- Achievements, lots of them. If you are completionist, you are in for a ride.
- Scrolling niconico-style comments that react to your gameplay, and
  YouTube-style superchats
- Combo tracking, reusing a platform twice breaks your combo.
- Viewer count that reacts to your gameplay. The more viewers you have, the
  more you get comments and superchats. Doing cool stuff hypes the chat!
- Crossplatform: Windows, Mac, Linux, Android, Web
- Very small size: Whole game is a 7MB executable, songs and fonts included!

![gameplay demo](.github/readme/demo.png)

![gameplay demo](.github/readme/menu.png)

![characters roster](.github/readme/characters.png)

## Planned

- [ ] Character skills. Unlock by obtaining multiple copies of the same
  character. Includes stuff like double jumps, starter shields, money bonus,
  etc.
- [ ] Google Play Store release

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
make android
make fmt
make clean
make web-lint
make web-serve
make web-online-smoke
make web-offline-smoke
```

## Debug

`--help`: Display all that.

`--volume <0..1>`: Launch at different audio volume. Useful so AI agents can
test the game without disturbing me.

`--force-unlock`: Run the game with everything unlocked. Does not save unlock
progress when started this way.

`--logo <path>`: Render a PNG of the logo in-engine. Used only for this README.

`--gallery`: Interactive sprites gallery.

`--gallery-shot <path> [--page n] [--height n] [--skin n] [--shatter t]
[--flip]`: Capture one page of the gallery.

`--screen-shot <screen> <path> [--skin id] [--background id] [--height m]`:
Capture a game screen. Available options:
title, main_menu, char_select, char_select_locked, gacha, gacha_page2,
gacha_stage, gacha_preview, gacha_preview_5, gacha_results, wardrobe, jukebox,
achievements, settings, play, play_demo, play_doomed, game_over, icons,
game_over_pb, wardrobe_backgrounds, stats, gacha_preview_skin, play_superchat,
play_superstar, wardrobe_platforms.
<br>Used by AI agents testing, but also for the showcase in this README.

`--event <kind>`: Custom run where this specific event happens repeatedly.
Available options:
all, break, moving, wrap, money, enemy, power, raid, bunny.

`--banner-shot <path>`: Renders the logo on top of a gameplay section. Useful
for social media opengraph banners.

`--characters <path>`: Renders the characters list.

`--stats`: Comments, superchats, and money statistics pulled from game values.

`--test-music-render`: Verify all music and SFX render properly, without
touching the graphics stack.


## License

MIT.
