//! All user-facing copy from DESIGN.md section 7. Pure ASCII, except the danmaku
//! chat lines in `assets/chat/`, whose non-ASCII chars must be Latin-1 or in
//! `assets/fonts/kaomoji-glyphs.txt` (drawn with the embedded kaomoji font subset).

pub const TITLE: &str = "OSHI HOP: 50/50";
/// Splash subtitles under the logo, one per line in `assets/subtitles.md`; one is picked at
/// random per launch.
pub fn subtitles() -> impl Iterator<Item = &'static str> {
    text_lines(include_str!("../../assets/subtitles.md"))
}

/// Game over cause line for a `GameState::death_cause_key`, from `assets/death_causes.md`.
pub fn death_cause(key: &str) -> &'static str {
    death_causes()
        .find(|(k, _)| *k == key)
        .map_or("", |(_, message)| message)
}

fn death_causes() -> impl Iterator<Item = (&'static str, &'static str)> {
    text_lines(include_str!("../../assets/death_causes.md"))
        .filter_map(|line| line.split_once(':'))
        .map(|(k, v)| (k.trim(), v.trim()))
}

/// Content lines of an embedded Markdown text file: blank lines, `#` headings and
/// single-line `<!-- ... -->` comments (used for franchise nods) are skipped.
pub fn text_lines(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("<!--"))
}
pub const TITLE_PROMPT: &str = "PRESS ENTER OR SPACE TO GO LIVE";
/// [`TITLE_PROMPT`] on touch devices.
pub const TITLE_PROMPT_TOUCH: &str = "TAP ANYWHERE TO GO LIVE";

pub const MENU_ITEMS: &[&str] = &[
    "PLAY",
    "CHARACTERS",
    "GACHA",
    "WARDROBE",
    "JUKEBOX",
    "MILESTONES",
    "SETTINGS",
    "STATS",
    "QUIT",
];

pub const PAUSE_TITLE: &str = "STREAM PAUSED";
pub const PAUSE_ITEMS: &[&str] = &["RESUME", "RESTART", "SETTINGS", "MAIN MENU"];

// Empty / locked states. The gacha-source hints live in `assets/gacha_lines.md`.
pub const LOCKED_MILESTONE: &str = "LOCKED - Complete Milestone";

// Unlockable backgrounds (DESIGN-BACKGROUNDS §6).
pub const BACKGROUND_TAB: &str = "BACKGROUNDS";
pub const STAGE_LOCKED: &str = "LOCKED";

/// Gacha result and toast lines from `assets/gacha_lines.md` (`key: text`),
/// loaded once.
pub fn gacha_line(key: &str) -> &'static str {
    static LINES: std::sync::OnceLock<std::collections::HashMap<&'static str, &'static str>> =
        std::sync::OnceLock::new();
    LINES
        .get_or_init(|| {
            text_lines(include_str!("../../assets/gacha_lines.md"))
                .filter_map(|l| l.split_once(':'))
                .map(|(k, text)| (k.trim(), text.trim()))
                .collect()
        })
        .get(key)
        .copied()
        .unwrap_or("")
}

/// Every key in `assets/gacha_lines.md`, sorted (tests + reviewability).
pub fn gacha_line_keys() -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = text_lines(include_str!("../../assets/gacha_lines.md"))
        .filter_map(|l| l.split_once(':'))
        .map(|(k, _)| k.trim())
        .collect();
    keys.sort_unstable();
    keys
}

// Niconico danmaku chat pools (DESIGN 7.3.3). Every line, once the optional trailing
// attribute marker is stripped, is <= 28 characters (not bytes). Lines are ASCII or
// kaomoji: a line may contain non-ASCII chars only when each one is Latin-1 or in
// `assets/fonts/kaomoji-glyphs.txt`, and such lines are drawn with the kaomoji font
// subset instead of Liberation Sans. The marker looks
// like `{count: 10, superchat: true}` at the very end of the line: `count` is the
// line's sampling weight (a line with count 10 is picked as if it appeared 10 times),
// `superchat: true` makes the line spawn only as a paying superchat, `superchat:
// false` makes it never spawn as one. The marker is never shown to the player.

/// Attributes parsed from a chat line's trailing `{...}` marker (see above).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineAttrs {
    /// Sampling weight; 1 when the line has no `count` attribute.
    pub count: u32,
    /// `Some(true)`: superchat-only line. `Some(false)`: never a superchat. `None`: normal roll.
    pub superchat: Option<bool>,
}

/// The attributes of a plain line without a marker.
pub const NO_ATTRS: LineAttrs = LineAttrs {
    count: 1,
    superchat: None,
};

/// Split a chat line into its display text and its attribute marker.
pub fn split_attrs(line: &'static str) -> (&'static str, LineAttrs) {
    let mut attrs = NO_ATTRS;
    if let Some(inner) = line.strip_suffix('}')
        && let Some(open) = inner.rfind('{')
        // Attribute markers are `key: value` lists; a bare `{k}` is a milestone label
        // placeholder (docs/chat-triggers.md "Nearing milestone") and stays in the text.
        && inner[open + 1..].contains(':')
    {
        for part in inner[open + 1..].split(',') {
            let Some((key, value)) = part.split_once(':') else {
                continue;
            };
            match key.trim() {
                "count" => {
                    if let Ok(n) = value.trim().parse::<u32>() {
                        attrs.count = n.max(1);
                    }
                }
                "superchat" => match value.trim() {
                    "true" => attrs.superchat = Some(true),
                    "false" => attrs.superchat = Some(false),
                    _ => {}
                },
                _ => {}
            }
        }
        return (&line[..open], attrs);
    }
    (line, attrs)
}

/// Parses one embedded chat file into a pool. `include_str!` makes each file a build
/// dependency: editing it needs a rebuild, and Android/web need no file access.
fn chat_file(text: &'static str) -> Vec<&'static str> {
    text_lines(text).collect()
}

macro_rules! chat_pools {
    ($($(#[$meta:meta])* $name:ident => $path:literal,)*) => {
        $(
            $(#[$meta])*
            pub fn $name() -> &'static [&'static str] {
                static LINES: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
                LINES.get_or_init(|| chat_file(include_str!(concat!("../../", $path))))
            }
        )*

        /// Every chat file under `assets/chat/`, in `chat_pools()` order. Tests compare
        /// this against the directory so a file can never be orphaned.
        pub const CHAT_FILE_PATHS: &[&str] = &[$($path,)*];

        /// Every chat pool, for copy checks.
        pub fn chat_pools() -> Vec<&'static [&'static str]> {
            vec![$($name(),)*]
        }
    };
}

chat_pools! {
    /// Random stream chatter: the ambient trickle from 15 m up, paced by the
    /// activity curve.
    ambient => "assets/chat/ambient.md",
    /// The run's one `hello` roll at 30 m; every line is also in ambient.md.
    opener => "assets/chat/opener.md",
    /// First pass of 250 m in a run.
    milestone_250 => "assets/chat/milestone_250.md",
    /// First pass of 500 m in a run.
    milestone_500 => "assets/chat/milestone_500.md",
    /// First pass of 1,000 m in a run.
    milestone_1000 => "assets/chat/milestone_1000.md",
    /// First pass of 1,500 m in a run.
    milestone_1500 => "assets/chat/milestone_1500.md",
    /// First pass of 2,500 m in a run.
    milestone_2500 => "assets/chat/milestone_2500.md",
    /// First pass of 3,000 m in a run.
    milestone_3000 => "assets/chat/milestone_3000.md",
    /// First pass of 5,000 m in a run.
    milestone_5000 => "assets/chat/milestone_5000.md",
    /// First pass of 7,500 m in a run.
    milestone_7500 => "assets/chat/milestone_7500.md",
    /// New personal best (prior best at least 100 m), once per run.
    new_pb => "assets/chat/new_pb.md",
    /// Two bunny spring or bumper boosts within 4 s.
    spring_streak => "assets/chat/spring_streak.md",
    /// Any power-up pickup.
    power_up => "assets/chat/power_up.md",
    /// Stomp pop on an enemy.
    enemy_pop => "assets/chat/enemy_pop.md",
    /// Pad caught near the screen bottom, or a Shield absorbing a hit.
    near_death => "assets/chat/near_death.md",
    /// After-death burst and trickle, the sad half of the mix.
    lament => "assets/chat/lament.md",
    /// After-death burst and trickle, the encouraging half of the mix.
    encourage => "assets/chat/encourage.md",
    /// New best this run, prior best at least 100 m (game over screen).
    pb_death => "assets/chat/pb_death.md",
    /// Final height under 150 m.
    short_run => "assets/chat/short_run.md",
    /// Final height 2,500 m or more, not a PB.
    high_run => "assets/chat/high_run.md",
    /// The run ended by falling, the default cause.
    cause_fell => "assets/chat/cause_fell.md",
    /// The run ended on an enemy hit; enemy-name lines live in the two files below.
    cause_enemy => "assets/chat/cause_enemy.md",
    /// The run ended on a slime hit; mixed with `cause_enemy.md`.
    cause_slime => "assets/chat/cause_slime.md",
    /// The run ended on a cloud hit; mixed with `cause_enemy.md`.
    cause_cloud => "assets/chat/cause_cloud.md",
    /// A glass decoy was the last pad touched before the fall.
    cause_glass => "assets/chat/cause_glass.md",
    /// The doomed state was active when the run ended (no rescue left).
    cause_doomed => "assets/chat/cause_doomed.md",
    /// Game over screen held for more than 20 s.
    waiting => "assets/chat/waiting.md",
    /// In-run height has not gone up for 5 s.
    stuck => "assets/chat/stuck.md",
    /// Special-event announcements and the completion superchat surge.
    event => "assets/chat/event.md",
    /// The fresh-pad combo reaches exactly 67; fires every time.
    combo_67 => "assets/chat/combo_67.md",
    /// Ambient draws and step bursts while the fresh-pad combo is 30+.
    combo_hot => "assets/chat/combo_hot.md",
    /// Inside the anticipation window before 1,000 / 2,500 / 5,000 / 7,500 m;
    /// `{k}` becomes 1k, 2.5k, 5k or 7.5k.
    near_milestone => "assets/chat/near_milestone.md",
    /// Shield breaks on an enemy hit.
    shield_lost => "assets/chat/shield_lost.md",
    /// Shield breaks under 10 s after being equipped.
    shield_quick_loss => "assets/chat/shield_quick_loss.md",
    /// First line of the doomed burst when a vanished one-time pad caused it.
    doomed_vanished => "assets/chat/doomed_vanished.md",
    /// The run can no longer be saved, before the actual fall.
    doomed => "assets/chat/doomed.md",
    /// Three or more bunny springs in a row, again on every further spring;
    /// `{k}` becomes the chain length.
    spring_chain => "assets/chat/spring_chain.md",
    /// A fresh-pad combo above 10 resets; `{k}` becomes the lost combo.
    combo_break => "assets/chat/combo_break.md",
    /// A Shield picked up while one is already active (Superstar).
    superstar => "assets/chat/superstar.md",
    /// A jump that wrapped through a screen border ended on a pad.
    wrap_jump => "assets/chat/wrap_jump.md",
    /// A stage transition started; `{stage}` is the new stage's name.
    new_stage => "assets/chat/new_stage.md",
    /// Death by spike.
    cause_spike => "assets/chat/cause_spike.md",
    /// Death by a winged slime; mixed with cause_enemy.md.
    cause_winged_slime => "assets/chat/cause_winged_slime.md",
    /// A spike smashed by a Shield or Superstar.
    spike_smash => "assets/chat/spike_smash.md",
    /// Energy drink picked up.
    energy_drink => "assets/chat/energy_drink.md",
    /// Goddess Halo picked up.
    goddess_halo => "assets/chat/goddess_halo.md",

    // Extra ambient lines per equipped background (DESIGN-BACKGROUNDS §6).
    /// Extra ambient lines for `shrine_stairs`.
    background_shrine_stairs => "assets/chat/background/shrine_stairs.md",
    /// Extra ambient lines for `city_pop_rooftop`.
    background_city_pop_rooftop => "assets/chat/background/city_pop_rooftop.md",
    /// Extra ambient lines for `manga_final_chapter`.
    background_manga_final_chapter => "assets/chat/background/manga_final_chapter.md",
    /// Extra ambient lines for `dome_tour_finale`.
    background_dome_tour_finale => "assets/chat/background/dome_tour_finale.md",
    /// Extra ambient lines for `streamer_bedroom`.
    background_streamer_bedroom => "assets/chat/background/streamer_bedroom.md",
    /// Extra ambient lines for `server_farm`.
    background_server_farm => "assets/chat/background/server_farm.md",
    /// Extra ambient lines for `hall_of_legends`.
    background_hall_of_legends => "assets/chat/background/hall_of_legends.md",
}

/// Ambient lines added while a specific background is equipped.
pub fn background_chat(bg_id: &str) -> &'static [&'static str] {
    match bg_id {
        "shrine_stairs" => background_shrine_stairs(),
        "city_pop_rooftop" => background_city_pop_rooftop(),
        "manga_final_chapter" => background_manga_final_chapter(),
        "dome_tour_finale" => background_dome_tour_finale(),
        "streamer_bedroom" => background_streamer_bedroom(),
        "server_farm" => background_server_farm(),
        "hall_of_legends" => background_hall_of_legends(),
        _ => &[],
    }
}

include!(concat!(env!("OUT_DIR"), "/bgm_chat_files.rs"));

/// Ambient lines added while a specific BGM is playing; a track without an
/// `assets/chat/bgm/<bgm_id>.md` adds nothing. Files are embedded by `build.rs`,
/// so dropping one in the folder is all it takes.
pub fn bgm_chat(bgm_id: &str) -> &'static [&'static str] {
    static POOLS: std::sync::OnceLock<Vec<(&'static str, Vec<&'static str>)>> =
        std::sync::OnceLock::new();
    POOLS
        .get_or_init(|| {
            BGM_CHAT_FILES
                .iter()
                .map(|&(id, text)| (id, chat_file(text)))
                .collect()
        })
        .iter()
        .find(|(id, _)| *id == bgm_id)
        .map_or(&[], |(_, lines)| lines.as_slice())
}

/// True when every char of `s` can be drawn: ASCII and Latin-1 are in Liberation
/// Sans, the rest must be in the embedded kaomoji font subset.
pub fn chat_line_is_displayable(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_ascii() || (c as u32) <= 0xFF || KAOMOJI_GLYPHS.contains(c))
}

/// Non-ASCII chars the embedded kaomoji font subset covers, one per character.
pub const KAOMOJI_GLYPHS: &str = include_str!("../../assets/fonts/kaomoji-glyphs.txt");

/// All copy strings, for checks that every user-facing default is ASCII (except the
/// kaomoji chat lines in the `assets/chat/` pools).
pub fn all() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = vec![
        TITLE,
        TITLE_PROMPT,
        TITLE_PROMPT_TOUCH,
        PAUSE_TITLE,
        LOCKED_MILESTONE,
        BACKGROUND_TAB,
        STAGE_LOCKED,
    ];
    out.extend(subtitles());
    out.extend_from_slice(MENU_ITEMS);
    out.extend_from_slice(PAUSE_ITEMS);
    out.extend(death_causes().map(|(_, message)| message));
    out.extend(text_lines(include_str!("../../assets/gacha_lines.md")));
    for pool in chat_pools() {
        out.extend_from_slice(pool);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtitles_fit_under_the_logo() {
        assert!(subtitles().count() > 0);
        for s in subtitles() {
            assert!(s.is_ascii() && s.len() <= 40, "{s}");
        }
    }

    #[test]
    fn non_chat_copy_is_ascii() {
        let pools = chat_pools();
        for s in all() {
            if pools.iter().any(|pool| pool.contains(&s)) {
                continue;
            }
            assert!(s.is_ascii(), "non-ASCII copy: {s}");
        }
    }

    /// Keys the code asks `gacha_line` for; keep in sync with the call sites.
    const USED_GACHA_KEYS: &[&str] = &[
        "won_5050",
        "lost_5050",
        "guaranteed",
        "result_new",
        "result_dupes_only",
        "duplicate",
        "duplicate_level",
        "new_background",
        "not_enough_money",
        "all_owned",
        "too_few_left",
        "locked_oshi",
        "locked_cosmetic",
        "locked_bgm",
    ];

    #[test]
    fn gacha_lines_file_matches_the_code() {
        let mut used = USED_GACHA_KEYS.to_vec();
        used.sort_unstable();
        assert_eq!(gacha_line_keys(), used, "unused or missing keys");
        for key in USED_GACHA_KEYS {
            let text = gacha_line(key);
            assert!(!text.is_empty(), "missing gacha line {key}");
            assert!(text.is_ascii(), "{key}: {text}");
        }
    }

    #[test]
    fn quips_and_chat_are_filled() {
        for key in [
            "fell",
            "soft_lock",
            "doomed",
            "glass",
            "enemy_slime",
            "enemy_cloud",
            "enemy_winged_slime",
            "spike",
        ] {
            assert!(!death_cause(key).is_empty(), "missing death cause {key}");
        }
        assert!(!ambient().is_empty());
        assert!(!spring_streak().is_empty());
        assert!(!enemy_pop().is_empty());
        assert!(!TITLE.is_empty());
    }

    #[test]
    fn chat_lines_are_short_and_unique_per_pool() {
        for pool in chat_pools() {
            // combo_67.md repeats its lines on purpose via `{count: ...}` (combo 67 surge).
            let unique = !std::ptr::eq(pool, combo_67());
            for (i, line) in pool.iter().enumerate() {
                let (display, _) = split_attrs(line);
                // `{stage}` becomes the stage's chat name, "world's end" at the longest.
                let display = display.replace("{stage}", "world's end");
                // The owner-approved combo-hot line is one character over the 28 cap.
                assert!(
                    display.chars().count() <= 28 || display == "chat we're witnessing history",
                    "too long: {line}"
                );
                assert!(
                    chat_line_is_displayable(line),
                    "non-displayable chat: {line}"
                );
                if unique {
                    assert!(!pool[..i].contains(line), "duplicate: {line}");
                }
            }
        }
        for line in opener() {
            assert!(line.is_ascii() && line.len() <= 28, "{line}");
        }
    }

    #[test]
    fn attribute_markers_are_well_formed() {
        for pool in chat_pools() {
            for line in pool {
                let Some(inner) = line.strip_suffix('}') else {
                    continue;
                };
                let Some(open) = inner.rfind('{') else {
                    panic!("unmatched marker: {line}");
                };
                // A bare `{k}` (milestone label) or `{stage}` (stage name) is a
                // placeholder, not an attribute marker.
                if !inner[open + 1..].contains(':') {
                    let marker = &inner[open + 1..];
                    assert!(marker == "k" || marker == "stage", "bare marker: {line}");
                    let (display, attrs) = split_attrs(line);
                    assert_eq!(&display, line, "placeholder stripped: {line}");
                    assert_eq!(attrs, NO_ATTRS, "{}", *line);
                    continue;
                }
                for part in inner[open + 1..].split(',') {
                    let (key, value) = part
                        .split_once(':')
                        .unwrap_or_else(|| panic!("bad attribute in: {line}"));
                    match key.trim() {
                        "count" => {
                            assert!(value.trim().parse::<u32>().is_ok(), "bad count in: {line}")
                        }
                        "superchat" => assert!(
                            matches!(value.trim(), "true" | "false"),
                            "bad superchat in: {line}"
                        ),
                        other => panic!("unknown attribute {other} in: {line}"),
                    }
                }
                // The marker must be at the end and the display text stays renderable.
                let (display, attrs) = split_attrs(line);
                assert!(
                    chat_line_is_displayable(display) && !display.is_empty(),
                    "{line}"
                );
                assert!(attrs.count >= 1, "{line}");
            }
        }
    }

    #[test]
    fn split_attrs_parses_count_and_superchat() {
        let (text, attrs) = split_attrs("SIX SEVEEEEN{count: 10}");
        assert_eq!(text, "SIX SEVEEEEN");
        assert_eq!(
            attrs,
            LineAttrs {
                count: 10,
                superchat: None
            }
        );
        let (text, attrs) = split_attrs("whale spotted{superchat: true}");
        assert_eq!(text, "whale spotted");
        assert_eq!(attrs.superchat, Some(true));
        let (text, attrs) = split_attrs("first!{superchat: false}");
        assert_eq!(text, "first!");
        assert_eq!(attrs.superchat, Some(false));
        let (text, attrs) = split_attrs("plain line");
        assert_eq!(text, "plain line");
        assert_eq!(
            attrs,
            LineAttrs {
                count: 1,
                superchat: None
            }
        );
        let (_, attrs) = split_attrs("both{count: 3, superchat: true}");
        assert_eq!(
            attrs,
            LineAttrs {
                count: 3,
                superchat: Some(true)
            }
        );
        // `{k}` is a milestone label placeholder, not an attribute marker: it stays in
        // the text whether it ends the line or sits mid-line.
        let (text, attrs) = split_attrs("almost {k}");
        assert_eq!((text, attrs), ("almost {k}", NO_ATTRS));
        let (text, attrs) = split_attrs("{k} soon...");
        assert_eq!((text, attrs), ("{k} soon...", NO_ATTRS));
        let (text, attrs) = split_attrs("copium for {k}{count: 2}");
        assert_eq!((text, attrs.count), ("copium for {k}", 2));
    }

    #[test]
    fn after_death_pool_sizes() {
        assert!(!lament().is_empty());
        assert!(!encourage().is_empty());
        assert!(!pb_death().is_empty());
        assert!(!short_run().is_empty());
        assert!(!high_run().is_empty());
        assert!(!cause_fell().is_empty());
        assert!(!cause_enemy().is_empty());
        assert!(!cause_slime().is_empty());
        assert!(!cause_cloud().is_empty());
        assert!(!cause_glass().is_empty());
        assert!(!cause_doomed().is_empty());
        assert!(!waiting().is_empty());
        assert!(!stuck().is_empty());
    }

    #[test]
    fn shield_loss_pools_are_filled() {
        assert!(!shield_lost().is_empty());
        assert!(!shield_quick_loss().is_empty());
    }

    #[test]
    fn doomed_pools_are_filled() {
        assert!(!doomed().is_empty());
        assert!(!doomed_vanished().is_empty());
    }

    /// Relative paths of every `.md` file under `assets/chat/`, `background/` included.
    fn chat_files_on_disk() -> Vec<String> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut dirs = vec![root.join("assets/chat")];
        let mut out = Vec::new();
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{dir:?}: {e}")) {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|e| e == "md") {
                    let rel = path.strip_prefix(root).unwrap();
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        out.retain(|path| !path.starts_with("assets/chat/bgm/"));
        out.sort();
        out
    }

    #[test]
    fn every_chat_file_is_wired_to_a_pool() {
        let mut wired = CHAT_FILE_PATHS.to_vec();
        wired.sort_unstable();
        assert_eq!(wired.len(), chat_pools().len(), "one file per pool");
        assert_eq!(chat_files_on_disk(), wired, "orphan or missing chat file");
        for (path, pool) in CHAT_FILE_PATHS.iter().zip(chat_pools()) {
            assert!(!pool.is_empty(), "{path} is empty");
        }
    }

    #[test]
    fn each_unlockable_background_has_chat_lines() {
        use crate::content::backgrounds;
        for def in backgrounds::BACKGROUNDS {
            let lines = background_chat(def.id);
            if def.id == backgrounds::DEFAULT_ID {
                assert!(lines.is_empty(), "the default has no extra lines");
            } else {
                assert!(lines.len() >= 15, "{}", def.id);
                let path = format!("assets/chat/background/{}.md", def.id);
                assert!(
                    CHAT_FILE_PATHS.contains(&path.as_str()),
                    "{} has chat but no {path}",
                    def.id
                );
            }
        }
    }

    #[test]
    fn every_bgm_chat_file_resolves_through_bgm_chat() {
        assert!(!BGM_CHAT_FILES.is_empty(), "no assets/chat/bgm files");
        for (stem, _) in BGM_CHAT_FILES {
            assert!(!bgm_chat(stem).is_empty(), "{stem} has no pool");
        }
        assert!(!bgm_chat("30k").is_empty());
        assert!(!bgm_chat("hologram_tubers").is_empty());
        assert!(bgm_chat("heartbreak_5050").is_empty(), "no file, no lines");
        assert!(bgm_chat("").is_empty());
    }
}
