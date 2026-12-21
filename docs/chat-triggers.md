# Chat triggers

Everything that makes the danmaku stream chat react. Keep this file in sync with the code:
the trigger enum and pools live in `src/game/danmaku.rs`, the lines in `assets/chat/`, and the
game calls them from `src/game.rs`. Detailed volume formulas are in DESIGN §7.3.

Status: **live** = in the game, **planned** = specified here, not implemented yet.

## Data files: `assets/chat/`

Every pool is one Markdown file, one comment per line, embedded with `include_str!` at build
time and loaded once by `src/content/copy.rs`; editing a file changes the chat after a rebuild,
and Android/web need no file access. Blank lines, `#` headings and `<!-- ... -->` comments are
skipped, so a comment can never be mistaken for a line (no line starts with `#` or `<!--`; the
one franchise nod is a comment).

```markdown
# Enemy pop

<!-- Stomp pop on an enemy. -->

BONK
the slime got you
```

Lines are as-is (no list markers), 28 characters max. Attribute markers stay at the end of the
line: `{count: N}` gives a line N sampling slots (a repeated meme line without duplicating it),
`{superchat: true|false}` forces or forbids the superchat roll, and `{k}` is replaced by the
milestone label in `near_milestone.md` and by the running event's name (`break gauntlet`,
`money rush`, ...) in `event.md`; event lines may reach 30 characters once filled in. Lines are ASCII or kaomoji: a non-ASCII
character must be Latin-1 or listed in `assets/fonts/kaomoji-glyphs.txt` (those lines are drawn
with the embedded Noto Sans JP subset font).

`assets/chat/background/<bg_id>.md` holds the two-or-more extra ambient lines for an equipped
background (DESIGN-BACKGROUNDS §6).

`assets/chat/bgm/<bgm_id>.md` holds the extra ambient lines while that BGM is playing in the
run, pooled at random with the regular ambient lines; a track without a file adds nothing
(only `bgm/30k.md` ships today).

## Where each pool lives

| Pool | File | Trigger |
|---|---|---|
| `Ambient` | `ambient.md` | Ambient timer, every height above 15 m |
| `Ambient` (opener) | `opener.md` | The once-per-run `hello` roll at 30 m |
| `M250` / `M500` / `M1000` / `M1500` | `milestone_250.md`, `milestone_500.md`, `milestone_1000.md`, `milestone_1500.md` | Height milestones |
| `M2500` / `M3000` / `M5000` / `M7500` | `milestone_2500.md`, `milestone_3000.md`, `milestone_5000.md`, `milestone_7500.md` | Height milestones |
| `NewPb` | `new_pb.md` | New personal best |
| `SpringStreak` | `spring_streak.md` | Bunny spring / bumper streak |
| `PowerUp` | `power_up.md` | Power-up pickup |
| `EnemyPop` | `enemy_pop.md` | Enemy pop |
| `NearDeath` | `near_death.md` | Near-death save |
| `SpringChain` | `spring_chain.md` | Bunny spring chain (3+ bunny springs in a row) |
| `ComboBreak` | `combo_break.md` | Combo break (a combo above 10 resets) |
| `ComboHot` | `combo_hot.md` | Combo hot ambient share and step bursts |
| `Combo67` | `combo_67.md` | Combo 67 surge |
| `NearMilestone` | `near_milestone.md` | Nearing a big milestone |
| `Event` | `event.md` | Special event start and clear |
| `ShieldLost` / `ShieldQuickLoss` | `shield_lost.md`, `shield_quick_loss.md` | Shield lost |
| `Superstar` | `superstar.md` | Superstar started (a shield picked up while shielded) |
| `Doomed` / `DoomedVanished` | `doomed.md`, `doomed_vanished.md` | Doomed burst |
| `Lament` / `Encourage` | `lament.md`, `encourage.md` | After-death burst and trickle |
| `PbDeath` / `ShortRun` / `HighRun` | `pb_death.md`, `short_run.md`, `high_run.md` | After-death context |
| `CauseFell` / `CauseEnemy` / `CauseGlass` / `CauseDoomed` | `cause_fell.md`, `cause_enemy.md`, `cause_glass.md`, `cause_doomed.md` | Cause of death |
| `CauseSlime` / `CauseCloud` / `CauseWingedSlime` | `cause_slime.md`, `cause_cloud.md`, `cause_winged_slime.md` | Enemy death, mixed with `CauseEnemy` lines (burst and trickle) |
| `CauseSpike` | `cause_spike.md` | Cause of death: landed on spikes |
| `NewStage` | `new_stage.md` | Stage transition (2,500 m, 5,000 m); `{stage}` becomes the stage name |
| `SpikeSmash` | `spike_smash.md` | A spike broken by Superstar or a Shield |
| `EnergyDrink` / `GoddessHalo` | `energy_drink.md`, `goddess_halo.md` | Those power-ups picked up |
| `Waiting` | `waiting.md` | Lurking after 20 s on the game over screen |
| `Stuck` | `stuck.md` | Height not going up for 5 s mid-run |
| Per-background ambient | `background/<bg_id>.md` | Equipped background |
| Per-BGM ambient | `bgm/<bgm_id>.md` | The run's playing BGM |

## How volume works

The Settings `CHAT` row multiplies regular (non-paying) comments only: `NONE` = `0`,
`A FEW` = `0.4`, `NORMAL` = `1` (default), `A LOT` = `1.75`, `ABUNDANT` = `2.5`. Every
line's superchat outcome (viewer-scaled roll, `{superchat: true|false}`, event surges,
premium death lines) is decided **before** the multiplier applies, so a superchat is
always shown at every level, including `NONE`, and superchat money is identical at all
five levels. Non-paying lines are kept with probability = the multiplier below `1`; above
`1`, each whole step adds a non-paying line from the same pool (with a fractional chance
for the remainder), forced to never pay. Extras take a lane only when no regular comment
is scrolling in it, so the band never overflows. A superchat ignores extras when it picks
a lane, so extras can never delay its payout (the hype train level at spawn sets the
amount); it may overlap an extra. At `NONE` the band shows superchats only.

One `activity(height_m)` curve (DESIGN §7.3.3) scales ambient chat, event chances and burst
sizes, and the fresh-pad combo feeds the same curve: the chat uses
`min(activity(h) + min(combo * 0.01, 0.25), 1.0)`, so a long streak makes the stream louder
even at low height. Below 1,000 m the curve accelerates (`0.20 * (h / 1000)^2`, floored at
`0.012`) so chat builds up on the way to 1,000 m instead of switching on there; ambient chat
follows that interval at every height above 15 m, with the single `hello` roll at 30 m as the
first line of a run. The run keeps a budget of 5 non-ambient comments below 1,000 m: events,
the 250/500 milestones and the PB share it, and ambient chat does not spend it.
Triggers marked **loud** below ignore that budget and the activity curve: they are rare,
skill-based moments the chat should always react to.

Every pool remembers its recent lines for the session, so the same line never shows twice in
a row. Comments never exceed 14 on screen.

## Superchats (the in-run money)

There are no collectible shards in the playfield anymore: money during a run comes from
superchats. Superchats only spawn while the run is climbing — `height_m` must have gone up
within the last 1 s (owner rule: no superchat while staying in place, height not going up);
forced surges are suppressed too. On every in-run comment spawn, roll
`p = clamp(0.06 + viewers * 0.00002, 0.06, 0.40) + combo * 0.004` against the Live Viewers HUD value
and the fresh-pad `combo`
(`(max(50, exp(0.268 * sqrt(height_m) - 2.08)) + enemies_defeated * 15) * (1 + hype)`,
DESIGN §2.2 "Combo hype"); milestone bursts roll at `2 x p`,
New PB bursts at `3 x p` (cap `0.70`). Two guarantees on top of the roll (owner rules):
the **500 m and 1,000 m milestone bursts always include at least one paying superchat**,
whatever the combo, and with a **combo above 40 a superchat is forced at least every 3 s**
while climbing. A superchat is a comment with a low-opacity (`30%` alpha)
colored rounded-rect pill behind the text (Gold `#FACC15`, Cyan `#38BDF8`, Pink `#F472B6`,
Lime `#A3E635`, Coral-Red `#FB7185`), its amount appended as `+N`
(`N = rand(4..10) + floor(height_m / 500)` Shards), the `superchat` fanfare SFX on spawn, the `+N`
flying into the HUD shard counter, and a chip pinned on the YouTube-style superchat ticker just
under the HUD bar (one chip per superchat, each with its own `6..20 s` countdown that grows with
the amount, up to `6` chips). Consecutive superchats still build a hype train (`HYPE xN` per
consecutive superchat, capped `x9`) shown as a small tag at the left of the ticker. After death,
colored comments are cosmetic only (no roll,
no sound, no payout). Full visual spec: DESIGN §7.3.1.

The hype train multiplies what each superchat pays: `round(N * (1 + 0.03 * (level - 1)))` using
the level *before* that payout joins the train, so the first chip pays base and `HYPE x9` pays
about `+24%`. Levels 0-1 pay base. The game applies the multiplier after the chat has settled
the base amount, so the CHAT frequency still never changes superchat money (the independence
test above holds at every level). The paid amount is what the `+N` pill, the ticker chip, its
colour/duration tier, the coin throw and the SFX tier use. The train also drives the RGB screen
treatment (off at levels 0-1, full at 9).

## In-run triggers

| Trigger | Condition | Reaction | Status |
|---|---|---|---|
| Ambient | Timer from the activity curve at every height above 15 m; the run's first roll is one "hello" roll at 30 m | 1 line: `Ambient`, or `Combo Hot` / `Near Milestone` while those rules apply (below) | live |
| **Too few viewers** | Live Viewers under 100 (roughly below 700 m); once per run, rolled at the 30 m `hello` roll below 1,000 m at 60%; spends the quiet-stream budget | 1-2 lines, `Too Few Viewers` | planned |
| Stuck | Height (best this run, above 15 m) has not gone up for 5 s; once per stall, re-armed when height rises | 1 line, `Stuck`; while still stuck, 60% of ambient draws come from `Stuck` | live |
| Height milestone | First time a run passes 250 / 500 / 1,000 / 1,500 / 2,500 / 3,000 / 5,000 / 7,500 m | Burst from that milestone's pool, sized by the activity table | live |
| New personal best | Run passes the prior best (if it was at least 100 m), once per run | Burst from `New PB`, 50% colored | live |
| Bunny spring / bumper streak | 2 boosts within 4 s; 8 s cooldown. From the third bunny spring in a row the bunny spring chain below replaces it | Up to 3 lines, `Spring Streak` | live |
| **Bunny spring chain** | 3 or more bunny springs in a row without landing on anything else (a pad or a stomp ends the chain); fires again on every further spring | 2 lines at 3-4 springs, 3 at 5-6, 4 from 7; `Spring Chain`, `{k}` = chain length (up to 99, then only the plain lines) | live |
| **Combo break** | The fresh-pad combo was above 10 and resets to 0 on a used pad (never on death) | 1-2 lines at 11-19, 3 at 20-49, 5 at 50-99, 7 from 100; `Combo Break`, `{k}` = the lost combo (up to 999) | live |
| Power-up pickup | Any power-up; 6 s cooldown | Up to 4 lines, `Power-Up` | live |
| Enemy pop | Stomp pop; 1.5 s cooldown, 85% chance, ignores the quiet budget | Up to 2 lines, `Enemy Pop` | live |
| **Near-miss** (loud) | Player passes within 12 px of a collidable enemy's hitbox without touching it (`near_miss.md`), see rules below; 6 s cooldown | 1-2 lines, `Near Miss` | planned |
| Near-death save | Pad caught near the screen bottom, or a Shield absorbs a hit; 8 s cooldown | Up to 4 lines, `Near-Death` | live |
| Glass break | A glass bait decoy shatters | No chat (owner rule: glass lines only on a glass death, from `cause_glass.md`) | live |
| Fresh-pad streak 10 | 10 landings in a row, each on a pad not landed on before this run | 1-2 lines, `Streak Hype` (normal activity rules) | planned |
| **Fresh-pad streak 20: frenzy** (loud) | Streak reaches 20 | Chat loses its mind, see below | planned |
| Streak +10 (loud) | Streak reaches 30, 40, 50, ... | Superseded by the live **Combo hot** step bursts, which use `Combo Hot` instead of `Streak Frenzy` | merged into Combo hot |
| **Streak lost** (loud) | A streak of 20+ ends (landing on a used pad) | 3 lines, `Streak Lost`; frenzy ends | planned |
| **Combo hot** | Fresh-pad combo is 30 or more (see the rules below) | Ambient lines come from `Combo Hot` at `0.45 + 0.4 * (combo - 30) / 70`; each new combo step (30, then every +10) queues 2 lines (3 from 50) | live |
| **Nearing milestone** | A run enters the last 15% of the way to 1,000 / 2,500 / 5,000 / 7,500 m, at most 200 m out (windows start at 850 / 2,275 / 4,625 / 7,300 m), and has not passed it | On entering: 2 lines, `Near Milestone` (ignores the quiet budget, respects the lane guard). Inside: 60% of ambient lines, or 40% while combo hot also applies, plus extra `Near Milestone` lines on a proximity ramp (rules below) | live |
| **Combo 67** (loud) | Fresh-pad combo reaches exactly 67 | 8 lines, `Combo 67`, at least two `SIX SEVEEEEN`; fires every time the combo hits 67 | live |
| **Money rush** (loud) | Superchat Shards gained in the last 10 s reach 10; 15 s cooldown | 2 lines, `Money Rush` (1 line below 1,000 m) | planned |
| **Stream raid** (event) | Time-bound special event, rolled on the Money Rush timer; lasts 12 s | Event announcement burst, then 2 extra ambient lines every 0.4 s; viewer target x2 (spring-smoothed; Money Rush unaffected), superchat roll x0.25, no combo-forced superchats, no completion surge | live |
| **Whale rush** (loud) | Superchat Shards gained in the last 10 s reach 25; 20 s cooldown; replaces Money rush | 4 lines, `Whale Rush`, gold-heavy | planned |
| Same-pad loop | 4 landings in a row on the same pad; 20 s cooldown | 1-2 lines, `Loop` | planned |
| Stomp combo | 2+ enemy stomps without touching a pad in between; 8 s cooldown | Up to 3 lines, `Combo` | planned |
| Clutch glass save | A glass decoy shatters under the player and they land on a pad within 1.5 s; 10 s cooldown | 2 lines, `Clutch` | planned |
| **Wrap jump** | A jump that wrapped through a screen border lands on a pad or bunny spring; 6 s cooldown (the hidden hype bonus below still applies every time) | Up to 2 lines, `Wrap Jump` (normal activity rules) | live |
| Wrap frenzy | 3 screen wraps within 4 s; 15 s cooldown | 1-2 lines, `Dizzy` | planned |
| Moving-pad streak | Landings in a row on moving pads (`moving_streak.md`): 4 = 1-2 lines, 7 = 3 lines, then every +3 = 3 lines; landing on any other pad resets it; 6 s cooldown between reactions | `Moving Streak`, steps scale | planned |
| **Moving-pad streak 10** (loud) | 10 moving pads in a row | 5 lines, `Moving Streak`, 50% colored | planned |
| **Doomed** (loud) | The run can no longer be saved, before the actual fall (`doomed.md`), see rules below; once per run | 3-4 lines, `Doomed`; lines about vanished one-time pads first if one caused it | live |
| **Special event start** (loud) | A special event (DESIGN §2.7) rolls above 1,000 m, one 4% roll per 80 m screen, 400 m cooldown after each | 3 lines, `Event` | live |
| **Special event clear** (loud) | Any special event's duration is reached | 8 forced superchats from the `Event` pool (every line pays out, `superchat` SFX each) | live |
| **Superstar** (loud) | A Shield is picked up while one is already active (DESIGN §2.4), starting or refreshing the 10 s Superstar | 3 lines, `Superstar`; ignores the quiet budget | live |
| **Shield lost** (loud) | Shield breaks on an enemy hit; 6 s cooldown | Up to 3 lines, `Shield Lost` | live |
| **New stage** (loud) | The climb crosses a stage line (Stage 2 at 2,500 m, WORLD'S END at 5,000 m) and the transition starts. Lines with `{stage}` read `stage 2` / `world's end` | 6 lines, `New Stage` | live |
| **Spike smash** (loud) | Landing on spikes with Superstar (the spikes break) or a Shield (spikes and shield both go; Shield lost fires too) | 2 lines, `Spike Smash` | live |
| **Energy drink** (loud) | Energy Drink picked up (Stage 2+) | 3 lines, `Energy Drink` | live |
| **Goddess Halo** (loud) | Goddess Halo picked up (World's End) | 4 lines, `Goddess Halo` | live |
| **Shield quick loss** (loud) | Shield breaks less than 10 s after being equipped (start, pickup, or regen); 6 s cooldown; replaces Shield lost for that break | Up to 3 lines, `Shield Quick Loss` | live |

### Fresh-pad streak rules

- A landing counts when the player auto-jumps off a platform (bunny springs, moving pads, break-after-use pads
  and glass decoys included). Landing on a pad already landed on this run cracks the combo
  instead of resetting it while the combo is colored: pink (21-50) allows 1 crack, yellow
  (51-99) allows 3, rainbow (100) allows 5; one more consecutive reuse past the allowance
  resets the streak to 0. At 20 or below a used pad still resets immediately. A fresh-pad
  landing or a spring bounce clears the crack count.
- Bouncing on a spring (bunny) always extends the streak, even when the pad underneath was
  already landed on this run (pad, then its bunny = 2 combo).
- Flight power-ups, enemy stomps and screen wraps neither count nor break the streak.
- From 5, a low-opacity `N combo` counter shows in the middle of the screen (big `N`,
  `combo` on the next line); from 20 it picks up color and a wobble, from 50 gold with
  an outline and a stronger pulse, and from 100 it cycles the rainbow (the combo keeps counting past 100). Under the `combo`
  label, one heart per crack the current tier allows shows the retries left; a heart
  hollows out each time a crack is consumed.
- At exactly 67 the combo fires the loud **Combo 67** surge (see the trigger table).

### Combo hot rules

- From a combo of 30 the stream turns loud: each ambient line is drawn from `Combo Hot` with
  probability `0.45 + 0.4 * (combo - 30) / 70` (45% at 30, 85% at 100), otherwise from the
  normal ambient pool.
- Crossing 30 and then every +10 (40, 50, ... 100) while the streak continues queues a step
  burst from `Combo Hot`: 2 lines at 30-49, 3 lines from 50. A step fires once per streak; the
  tracking resets when the combo drops below 30 (a lost or cracked streak), so reaching 30
  again fires again. These bursts ignore the quiet budget but respect the lane guard.
- Combo 67 keeps its own surge; it is not a multiple of 10, so no step lands on it.

### Nearing milestone rules

- Big milestones: 1,000 / 2,500 / 5,000 / 7,500 m. The anticipation window is the last 15% of
  the way to the milestone from the previous big milestone (or 0), capped at 200 m, so it
  opens at 850 / 2,275 / 4,625 / 7,300 m. The window closes when the milestone is passed (its
  normal milestone burst then fires as usual).
- Entering a window the first time in a run queues 2 lines from `Near Milestone`; it ignores
  the quiet budget (1,000 m is inside the old quiet zone) but respects the lane guard.
- Inside a window every ambient line is drawn from `Near Milestone` at 60%. While combo hot
  also applies, the anticipation share drops to 40% and `Combo Hot` takes 85% of the rest
  (0.6 x 0.85 = 51%); otherwise the rest is normal ambient.
- On top of that, a second cadence ramps with proximity: every `1 / near_rate(p)` seconds a
  `Near Milestone` line fires, where `p` is the fraction of the window already covered
  (0 at the edge, 1 at the milestone). `near_rate` is a quadratic ramp from 0.25 lines/s at
  the window edge to 2 lines/s from 85% of the window on, so at 975 m of the 1,000 m window
  chat gets almost 2 anticipation lines per second. It ignores the quiet budget like the
  entry burst and respects the lane guard; the CHAT frequency thins these like any other
  regular line.
- Lines may carry `{k}`, replaced by the milestone label: 1k, 2.5k, 5k, 7.5k. The label never
  reaches the screen, and `{k}` is not mistaken for a trailing attribute marker.

### Doomed rules

The verdict below must hold without a break for 2 s (`DOOMED_CONFIRM_S`) before the run counts
as doomed: only then does the screen dim, the UNRECOVERABLE label show, the `Doomed` burst fire and
a soft-lock start raising the camera. An ordinary fall usually ends the run before that.

Checked every step while the player is falling (`vy > 0`) and no flight power-up is active:
- Rescues: every solid pad (ordinary glass decoys don't count — they shatter on contact;
  break-after-use pads with bounces left do), every bunny spring and every stompable enemy between the
  player's feet and the fall line.
- A rescue is reachable if the player can get under it in time: horizontal distance (with
  screen wrap) <= max speed x the time left to fall to that height (current `vy`, gravity,
  terminal speed), with a small margin.
- Doomed when no rescue is reachable and nothing else can save the run (no Shield
  effect applies to falls; perks are removed from the game, so nothing else saves a fall).
- Soft-lock rule, also checked whenever the player is not falling (and after the fall
  check above finds a rescue). Walk a reachability graph over the landable surfaces in the
  world: bouncing pads (Regular, Moving, Bumper, break-after-use with bounces left),
  springs and stompable alive enemies. An edge exists when the
  next top is at most the launch apex above the current one (minus 4 px) and above the
  fall line, and within max speed x the flight time horizontally (screen wrap included;
  moving pads and clouds cover their whole travel range). Break-after-use pads with bounces left
  count like normal pads. The run is safe only when the reachable set lands on the highest
  generated pad itself (or a spring on it); a set that merely passes within one jump apex
  *below* that pad does not count, because the frontier can be horizontally out of reach
  from there. Anything that cannot land on the frontier is a closed loop below the climb
  and the run is doomed (the "bouncing forever between two pads" case).
- The verdict must hold for 2 s without a single break. The slow BFS verdict is held
  between checks and fed to the timer every step: it must not be recomputed or reset on
  the in-between frames, or the 2 s confirmation can never be reached and a real
  soft-lock never latches. A good-playing bot never trips it: the fuzz test in
  `src/game.rs` (`fuzz_finds_no_missed_or_false_doom`) plays thousands of runs with the
  real 2 s delay and requires zero missed stalls and zero false dooms.
- `Doomed` fires at most once per run, `loud`, on the first frame either check (fall or
  soft-lock) marks the run doomed. It queues 3-4 lines and spends no quiet budget. If the
  last pad the player bounced on was a one-time pad that has now vanished (the "we used the
  pad we needed" case), the first line comes from the vanished-pad lines below, the rest from
  the general ones. It only fires on an actual doomed verdict and never again after the run
  has ended, so it does not double the after-death fall burst.
- While doomed, the screen darkens a bit (a black veil over the world, fading in/out over
  ~0.3 s with the current condition — it lifts again if a rescue comes into reach; the HUD
  stays on top). Pads below the fall line still count as rescues until the player's top
  actually passes the line.
- A soft-lock also raises the camera like rising lava: after a 1 s grace, the camera climbs
  at 50 px/s while the soft-lock holds, so the fall line catches the player and the normal
  fall game over ends the run (roughly 4-7 s in total; the exact time depends on how far
  the player is from the line). It stops if the run becomes savable again and never moves
  back down; the run is not ended early.
- The after-death cause is the normal one (`Fell`), except when the doomed state was active at
  death: that is tracked as the `Doomed` cause (`cause_doomed.md`, game over key `doomed`,
  "Softlocked yourself"). A soft-lock implies doomed, so it reports `doomed` too.

### Near-miss rules

- Checked every step against every alive, collidable enemy: the gap between the player's
  rect and the enemy's hit rect (hitboxes are already 0.85x the art) reaches 12 px or less
  without the two overlapping.
- Not a near-miss: stomps (overlap from above ends in a pop), Shield absorbs,
  invulnerability frames, knocked-away enemies, and anything during a flight power-up.
- `Near-miss` is **loud**: it fires even in the quiet stream below 1,000 m and ignores the
  activity curve, with a 6 s cooldown between reactions.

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
| Cause: glass | The last pad touched before the fall was a glass decoy (it shattered) | `Glass` |
| Cause: enemy | The run ended on an enemy hit | `Enemy`, mixed with the killer's own pool |
| Cause: spike | The run ended landing on spikes (not an enemy: no kill or miss counted) | `Spike` |
| Cause: fell | Otherwise | `Fell` |
| New PB | New best this run, prior best at least 100 m | `PB In Death` |
| Short run | Final height under 150 m | `Short Run` |
| High run | Final height 2,500 m or more, not a PB | `High Run` |
| Always | Burst, then a trickle that slows down but never stops | `Lament`, `Encouragement` |
| Waiting | More than 20 s on the game over screen (never before) | `Waiting` (plus `Encouragement`) |

**Death burst size** follows the run's peak Live Viewers, interpolated on `log10(viewers + 1)`:
5 lines at 0 viewers (the minimum at any height), ~20 at 100, ~50 at 1,000, ~70 at 10,000,
capped at 80. Half the lines (rounded up) name the cause of death, interleaved with the rest:
PB lines (2 when it is a PB), a short/high run line, then lament and encouragement. A PB leads
with a PB line; otherwise the cause goes first. A pool used up mid-burst starts over. Lines
queue 0.14-0.32 s apart, so a big burst plays out over several seconds. The CHAT frequency
setting thins or tops up these lines like any other.

Trickle speed follows the final height (DESIGN §7.3.4 table). The trickle
holds the `Waiting` pool back for the first 20 s: without it the mix is ~62% `Encouragement`
and the rest split between `Lament` and the cause pool; below 1,000 m it is encouragement
only. After 20 s the trickle settles into ~55% `Waiting`, 45% `Encouragement`.

## New pools (ASCII or kaomoji, 28 characters max)

**Too Few Viewers**: `where is everyone` | `its so quiet in here` | `just us today?` |
`empty stream arc` | `hello? anyone?` | `crickets` | `viewers: 20 lmao` |
`the algorithm forgot us` | `mods asleep` | `say something lol`

**Streak Hype**: `no repeats??` | `fresh pads only` | `clean route` | `she's cooking` |
`10 new pads in a row` | `dont look back` | `route planning arc` | `efficient climb`

**Streak Frenzy**: `AAAAAAAAA` | `HOW` | `WHAT IS THIS ROUTE` | `CHAT IS SHE GOD` |
`W W W W W` | `888888888888` | `CLIP IT CLIP IT` | `NO REPEATS ALL GAME` | `IM SHAKING` |
`STREAK STREAK STREAK` | `dont blink chat` | `world record pace??` | `LOCKED IN` |
`my heart cant take this` | `HOLY` | `TAS run???`

**Streak Lost**: `NOOO THE STREAK` | `it was so clean` | `streak diff` | `pain.` |
`we were so back` | `rip streak` | `the old pad got her`

**Combo 67** (the pool lists `SIX SEVEEEEN` several times on purpose, so one surge shows
it more than once): `SIX SEVEEEEN` | `6 7` | `67 67 67` | `SIX SEVEN` | `6 7 6 7 6 7` |
`SIX SEVEEEN`

**Combo Hot** (combo 30+): `cooking` | `COOKING` | `let her cook` | `LET HER COOK` |
`she's cooking fr` | `chef mode` | `yoooo` | `YOOOOOO` | `actual pro??` | `is she a pro player` |
`streamer cracked??` | `she's CRACKED` | `no misses??` | `HOW is she not missing` |
`clean clean clean` | `dont choke now` | `nobody talk` | `chat dont jinx it` | `DONT JINX IT` |
`locked in fr` | `hands diff` | `insane combo` | `this combo is crazy` | `someone clip that` |
`CLIP IT` | `frame perfect` | `she's in the zone` | `keep going keep going` | `is this a replay` |
`speedrunner energy` | `how is this legal` | `chat we're witnessing history` | `888888` |
`www she's not stopping` | `W combo`

**Near Milestone** (`{k}` = 1k / 2.5k / 5k / 7.5k): `{k} soon...` | `{k} incoming` |
`almost {k}` | `{k} IS RIGHT THERE` | `{k} {k} {k}` | `first try {k}??` | `copium for {k}` |
`she can do it` | `SHE CAN DO IT` | `believers unite` | `believers where you at` |
`doubters leaving chat` | `dont fall now` | `DONT FALL` | `hands steady` | `breathe` |
`chat hold your breath` | `so close` | `SO CLOSE` | `come onnnn` | `COME ON` | `nobody move` |
`im not breathing` | `i cant watch` | `praying` | `push push push` | `just a bit more` |
`WE BELIEVE` | `omg is this it?` | `is this it??`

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

**Near Miss**: `SO CLOSE` | `near miss!!` | `pixel dodge` | `threaded the needle` |
`HOW` | `clip that` | `hitbox diff` | `that was not luck` | `clean dodge` |
`i blinked and missed it` | `close one!!` | `not today` | `grazed it` | `my heart`

**Moving Streak**: `surfing the pads` | `moving pads only??` | `conveyor queen` |
`she likes them moving` | `timing god` | `the floor is static` | `ride the wave` |
`chasing platforms` | `zoom zoom pads` | `how is she timing this` | `MOVING PAD MASTER` |
`never touched a still pad`

**Event** (special-event announcements and the completion surge): `EVENT INCOMING` |
`special event!!` | `what is happening` | `chat lock in` | `this is not a drill` |
`event arc` | `rare event spotted` | `stream going crazy` | `everyone focus` |
`clip it clip it`

**Doomed Vanished** (first line of the burst when a vanished one-time pad caused the
doom): `the pad is GONE` | `she needed that pad` | `one-time pad betrayal` |
`used the stairs, ate them` | `no way back up` | `the used pad vanished` |
`it dissolved under her` | `shouldve saved that pad`

**Doomed**: `its over` | `chat its over` | `no pads left` | `shes not making it` |
`pray` | `F incoming` | `i cant watch this` | `down she goes` | `this is the end` |
`nothing left to land on` | `that was the last rescue` |
`no save coming` | `she knows it too` | `we all saw it` | `doomed from here` |
`watching in slow motion` | `the run is over` | `(；ω；)` | `o7` | `no clutch this time` |
`so close too`

**Superstar** (a shield picked up while one is already active): `SUPERSTAR!!` |
`invincible arc` | `she is the star now` | `GOLDEN HOUR` | `star power!!` | `she's glowing` |
`untouchable` | `SUPERSTAR oshi` | `51/50 energy` | `yellow flash!!` | `chat is blinded` |
`all enemies gone` | `star arc unlocked` | `bounce bounce bounce` | `she ate a star` |
`W SUPERSTAR`

**Shield Lost** (shield breaks on an enemy hit): `shield down!!` | `the shield broke` |
`o7 shield` | `rip the shield` | `shield gone www` | `that shield had one job` |
`shield diff failed` | `no more safety net` | `shield shattered` | `shield popped`

**Shield Quick Loss** (shield breaks under 10 s after equipping): `10 SECONDS?!` |
`instant shield break` | `that was fast www` | `shield speedrun` | `equip and break??` |
`under 10s shield` | `new shield who dis` | `shield lasted 0s` | `worst shield ever` |
`shield any% lost`

