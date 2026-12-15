# Chat triggers

Everything that makes the danmaku stream chat react. Keep this file in sync with the code:
the trigger enum and pools live in `src/game/danmaku.rs`, the lines in `src/content/copy.rs`,
and the game calls them from `src/game.rs`. Detailed volume formulas are in DESIGN §7.3.

Status: **live** = in the game, **planned** = specified here, not implemented yet.

## Data files: `assets/comments/` (planned)

Each trigger is one Markdown file in `assets/comments/`, named after the trigger
(`default.md`, `almost_game_over.md`, `enemy_kill.md`, `fresh_streak.md`, ...). The game reads
them; editing a file changes the chat without touching code. They are embedded at build time
(like `assets/midi/`), so a rebuild picks up changes and Android/web need no file access.
A test loads every file and fails on an unknown key, a missing field, a bad value or a line
over 28 characters.

```markdown
---
trigger: enemy_kill       # game event this file reacts to (must match a known trigger)
enabled: true
cooldown_s: 5.0           # minimum time between two reactions
chance: activity          # number 0..1, or "activity" = 0.15 + 0.85 * activity(height)
loud: false               # true = ignores the quiet-stream budget below 1,000 m
burst:
  min: 1                  # lines per reaction at activity 0 (or below the first step)
  max: 2                  # lines per reaction at activity 1
  scale: activity         # "activity" (lerp min..max by activity), "steps" or "fixed"
steps:                    # optional, for "steps": value thresholds -> burst size
  - at: 20                # e.g. streak length, meters, shards in the window
    burst: 6
colored_share: 0.18       # share of lines drawn colored / gold
window_s: 10.0            # optional, for rate triggers (money rush): rolling window
threshold: 10             # optional, value that fires the trigger inside the window
---

One comment per line, as-is (no list markers), pure ASCII, 28 characters max. Blank lines are ignored.

BONKED
the slime got you
```

`default.md` is the ambient chat and also holds the global volume settings (the
`activity(height)` curve breakpoints, the quiet-stream budget, the on-screen guard and hard
cap). The game over pools live in files too (`death_glass.md`, `death_lament.md`, ...), with
the pacing table in `death.md`'s frontmatter. Each table row below names its file.

## How volume works

One `activity(height_m)` curve (DESIGN §7.3.3) scales ambient chat, event chances and burst
sizes. Below 1,000 m the chat is a "quiet stream": the whole run gets a budget of 3 comments.
Triggers marked **loud** below ignore that budget and the activity curve: they are rare,
skill-based moments the chat should always react to.

Every pool remembers its recent lines for the session, so the same line never shows twice in
a row. Comments never exceed 14 on screen.

## In-run triggers

| Trigger | Condition | Reaction | Status |
|---|---|---|---|
| Ambient | Timer from the activity curve; one "hello" roll at 30 m below 1,000 m | 1 line, `Ambient` pool | live |
| Height milestone | First time a run passes 250 / 500 / 1,000 / 1,500 / 2,500 / 3,000 / 5,000 / 7,500 m | Burst from that milestone's pool, sized by the activity table | live |
| New personal best | Run passes the prior best (if it was at least 100 m), once per run | Burst from `New PB`, 50% colored | live |
| Spring / Zipline streak | 2 boosts within 4 s; 8 s cooldown | Up to 3 lines, `Spring Streak` | live |
| Power-up pickup | Any power-up; 6 s cooldown | Up to 4 lines, `Power-Up` | live |
| Enemy pop | Stomp pop (or a perk pop); 5 s cooldown | Up to 2 lines, `Enemy Pop` | live |
| Near-death save | Pad caught near the screen bottom, or a Whale Shield absorbs a hit; 8 s cooldown | Up to 4 lines, `Near-Death` | live |
| Fresh-pad streak 10 | 10 landings in a row, each on a pad not landed on before this run | 1-2 lines, `Streak Hype` (normal activity rules) | planned |
| **Fresh-pad streak 20: frenzy** (loud) | Streak reaches 20 | Chat loses its mind, see below | planned |
| **Streak +10** (loud) | Streak reaches 30, 40, 50, ... while in frenzy | 4 lines, `Streak Frenzy`, 70% colored/gold | planned |
| **Streak lost** (loud) | A streak of 20+ ends (landing on a used pad) | 3 lines, `Streak Lost`; frenzy ends | planned |
| **Money rush** (loud) | Shards gained in the last 10 s reach 10; 15 s cooldown | 2 lines, `Money Rush` (1 line below 1,000 m) | planned |
| **Whale rush** (loud) | Shards gained in the last 10 s reach 25; 20 s cooldown; replaces Money rush | 4 lines, `Whale Rush`, gold-heavy | planned |
| Same-pad loop | 4 landings in a row on the same pad; 20 s cooldown | 1-2 lines, `Loop` | planned |
| Stomp combo | 2+ enemy stomps without touching a pad in between; 8 s cooldown | Up to 3 lines, `Combo` | planned |
| Clutch glass save | A glass decoy shatters under the player and they land on a pad within 1.5 s; 10 s cooldown | 2 lines, `Clutch` | planned |
| Wrap frenzy | 3 screen wraps within 4 s; 15 s cooldown | 1-2 lines, `Dizzy` | planned |
| Moving-pad streak | Landings in a row on moving pads (`moving_streak.md`): 4 = 1-2 lines, 7 = 3 lines, then every +3 = 3 lines; landing on any other pad resets it; 6 s cooldown between reactions | `Moving Streak`, steps scale | planned |
| **Moving-pad streak 10** (loud) | 10 moving pads in a row | 5 lines, `Moving Streak`, 50% colored | planned |
| **Doomed** (loud) | The run can no longer be saved, before the actual fall (`doomed.md`), see rules below; once per run | 3-4 lines, `Doomed`; lines about vanished one-time pads first if one caused it | planned |

### Fresh-pad streak rules

- A landing counts when the player auto-jumps off a platform (springs, conveyors, ghost pads
  and glass decoys included). Landing on a pad already landed on this run resets the streak to 0.
- Bouncing on a spring (bunny) always extends the streak, even when the pad underneath was
  already landed on this run (pad, then its bunny = 2 combo).
- Flight power-ups, enemy stomps and screen wraps neither count nor break the streak.
- From 10, a small streak counter shows under the height in the HUD (drawn, no text glyphs).

### Doomed rules

Checked every step while the player is falling (`vy > 0`) and no flight power-up is active:
- Rescues: every solid pad (glass decoys don't count, ghost pads with bounces left do),
  every spring and every stompable enemy between the player's feet and the fall line.
- A rescue is reachable if the player can get under it in time: horizontal distance (with
  screen wrap) <= max speed x the time left to fall to that height (current `vy`, gravity,
  terminal speed), with a small margin.
- Doomed when no rescue is reachable and nothing else can save the run (no Whale Shield
  effect applies to falls; an unused Safe Mode perk means not doomed).
- `Doomed` fires at most once per run, `loud`. If the last pad the player bounced on was a
  one-time pad that has now vanished (the "we used the pad we needed" case), the first line
  comes from the vanished-pad lines below, the rest from the general ones.
- The after-death chat keeps its normal cause (`Fell`).

### Frenzy (streak 20+)

- On reaching 20: a burst of 6 lines from `Streak Frenzy`, 60% colored.
- While the streak stays at 20 or more, ambient comments come every 0.6 to 1.0 s from
  `Streak Frenzy`, the on-screen guard rises to the hard cap of 14, and comments scroll 15%
  faster. The viewer count in the HUD climbs while it lasts.
- When the streak breaks: the `Streak Lost` burst, then normal activity resumes 3 s later.

## After-death triggers (game over screen)

Chat keeps scrolling over the game over panel (DESIGN §7.3.4); it takes no input.

| Context | Condition | Pools |
|---|---|---|
| Cause: glass | The last pad touched was a glass decoy within 3 s of the fall | `Glass` |
| Cause: enemy | The run ended on an enemy hit | `Enemy` |
| Cause: fell | Otherwise | `Fell` |
| New PB | New best this run, prior best at least 100 m | `PB In Death` |
| Short run | Final height under 150 m | `Short Run` |
| High run | Final height 2,500 m or more, not a PB | `High Run` |
| Always | Burst, then a trickle that slows down but never stops | `Lament`, `Encouragement`, `Waiting` |

Burst size and trickle speed follow the final height (DESIGN §7.3.4 table).

## New pools (pure ASCII, 28 characters max)

**Streak Hype**: `no repeats??` | `fresh pads only` | `clean route` | `she's cooking` |
`10 new pads in a row` | `dont look back` | `route planning arc` | `efficient climb`

**Streak Frenzy**: `AAAAAAAAA` | `HOW` | `WHAT IS THIS ROUTE` | `CHAT IS SHE GOD` |
`W W W W W` | `888888888888` | `CLIP IT CLIP IT` | `NO REPEATS ALL GAME` | `IM SHAKING` |
`STREAK STREAK STREAK` | `dont blink chat` | `world record pace??` | `LOCKED IN` |
`my heart cant take this` | `HOLY` | `TAS run???`

**Streak Lost**: `NOOO THE STREAK` | `it was so clean` | `streak diff` | `pain.` |
`we were so back` | `rip streak` | `the old pad got her`

**Money Rush**: `money money money` | `shards printer` | `cha-ching` | `rich arc` |
`the economy is booming` | `pull fund secured` | `stonks`

**Whale Rush**: `WHALE ALERT` | `SHE IS RICH` | `10-pull money incoming` | `budget? what budget` |
`shards raining` | `pity fund: FULL` | `the bank called`

**Loop**: `is she stuck` | `loop stream` | `same pad again?` | `afk?` | `bouncing in place` |
`that pad pays rent`

**Combo**: `COMBO` | `double stomp!!` | `air chain` | `never touched the ground` | `chain it`

**Clutch**: `CLUTCH` | `saved by a pixel` | `glass who?` | `that was close` | `reflexes!!`

**Dizzy**: `im dizzy` | `wrap wrap wrap` | `portal gaming` | `which side is she on` |
`edge lord`

**Moving Streak**: `surfing the pads` | `moving pads only??` | `conveyor queen` |
`she likes them moving` | `timing god` | `the floor is static` | `ride the wave` |
`chasing platforms` | `zoom zoom pads` | `how is she timing this` | `MOVING PAD MASTER` |
`never touched a still pad`

**Doomed** (vanished-pad lines first, then general): `the pad is GONE` |
`she needed that pad` | `one-time pad betrayal` | `used the stairs, ate the stairs` |
`no way back up` / `its over` | `chat its over` | `no pads left` | `shes not making it` |
`pray` | `F incoming` | `i cant watch` | `down she goes` | `this is the end`

