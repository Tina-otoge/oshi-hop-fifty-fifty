//! All user-facing copy from DESIGN.md section 7. Pure ASCII only.

pub const TITLE: &str = "OSHI HOP: 50/50";
pub const SUBTITLE: &str = "A Pity-Fueled Vertical Ascent";
pub const TITLE_PROMPT: &str = "PRESS ENTER OR SPACE TO GO LIVE";

pub const MENU_ITEMS: &[&str] = &[
    "PLAY",
    "CHARACTERS",
    "GACHA & SHOP",
    "WARDROBE",
    "JUKEBOX",
    "MILESTONES",
    "SETTINGS",
    "QUIT",
];

pub const PAUSE_TITLE: &str = "STREAM PAUSED";
pub const PAUSE_ITEMS: &[&str] = &["RESUME", "RESTART", "SETTINGS", "MAIN MENU"];

// Empty / locked states.
pub const LOCKED_CHARACTER_S: &str = "LOCKED - Pull on Banner or Spark for 150";
pub const LOCKED_CHARACTER_A: &str = "LOCKED - Pull on Banner or Spark for 75";
pub const LOCKED_COSMETIC: &str = "LOCKED - Pull on Banner or Buy in Spark Shop";
pub const LOCKED_MILESTONE: &str = "LOCKED - Complete Milestone";
pub const NOT_ENOUGH_SHARDS: &str = "NOT ENOUGH SHARDS! CLIMB HIGHER!";
pub const ALL_OWNED: &str = "WHALE STATUS ACHIEVED! EVERYTHING OWNED.";

/// 16 randomized game-over lines (DESIGN 7.2).
pub const GAME_OVER_QUIPS: &[&str] = &[
    "Lost the 50/50 to gravity.",
    "Skill issue? No, clearly a flat-DEF substat roll.",
    "Chat is clipping that fall in 4K.",
    "One day, after dinner, my jump arc missed.",
    "9 blues and 1 broken platform.",
    "Mods, ban that Salt Cloud immediately.",
    "Scuffed stream, see you next vertical!",
    "Should have built more Guts.",
    "Out of Waveplates and out of luck.",
    "Hard pity could not save that landing.",
    "Certified 0-cycle wipeout.",
    "The Pebble Tax has been collected.",
    "Endfield conveyor belt took my dignity.",
    "Nah, I'd bounce. (Did not bounce.)",
    "Copium Glass never holds for long.",
    "Time to blame the ping and run it back.",
];

/// Height (meters) -> stream chat pop-in text (DESIGN 7.3).
pub const CHAT_TOASTS: &[(u32, &str)] = &[
    (250, "CHAT: \"wait they are actually cooking?!\""),
    (500, "CHAT: \"500m!! drop a hop-boo in chat\""),
    (1000, "CHAT: \"1000M VERIFIED!! clip it clip it\""),
    (1500, "CHAT: \"sunset arc unlocked, stay locked in\""),
    (2500, "CHAT: \"2500m?? streamer locked in at 3am\""),
    (3000, "CHAT: \"night stream vibes!! dont look down\""),
    (5000, "CHAT: \"5000M WHALE ASCENT!! ABSOLUTE CINEMA\""),
    (7500, "CHAT: \"is this a world record or copium?\""),
];

// Gacha pull result lines (DESIGN 7.4).
pub const PULL_S_WON: &str = "50/50 WON!! GOLD METEOR CAME HOME!";
pub const PULL_S_GUARANTEED: &str = "GUARANTEED PITY PAID OFF! WELCOME HOME!";
pub const PULL_S_LOST: &str = "LOST THE 50/50... NEXT S-RANK IS GUARANTEED!";
pub const PULL_A_BEST: &str = "PURPLE GLOW! SOLID PULL!";
pub const PULL_B_ONLY: &str = "Blue envelope pain. Stay strong, Sensei.";
pub const PULL_DUPLICATE: &str = "Duplicate! Converted into Spark Tokens.";

/// The six pull-result lines in DESIGN 7.4 order.
pub const PULL_LINES: &[&str] = &[
    PULL_S_WON,
    PULL_S_GUARANTEED,
    PULL_S_LOST,
    PULL_A_BEST,
    PULL_B_ONLY,
    PULL_DUPLICATE,
];

/// All copy strings, for checks that every user-facing default is ASCII.
pub fn all() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = vec![
        TITLE,
        SUBTITLE,
        TITLE_PROMPT,
        PAUSE_TITLE,
        LOCKED_CHARACTER_S,
        LOCKED_CHARACTER_A,
        LOCKED_COSMETIC,
        LOCKED_MILESTONE,
        NOT_ENOUGH_SHARDS,
        ALL_OWNED,
        PULL_S_WON,
        PULL_S_GUARANTEED,
        PULL_S_LOST,
        PULL_A_BEST,
        PULL_B_ONLY,
        PULL_DUPLICATE,
    ];
    out.extend_from_slice(MENU_ITEMS);
    out.extend_from_slice(PAUSE_ITEMS);
    out.extend_from_slice(GAME_OVER_QUIPS);
    out.extend_from_slice(PULL_LINES);
    out.extend(CHAT_TOASTS.iter().map(|(_, s)| *s));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_copy_is_ascii() {
        for s in all() {
            assert!(s.is_ascii(), "non-ASCII copy: {s}");
        }
    }

    #[test]
    fn quip_and_toast_counts() {
        assert_eq!(GAME_OVER_QUIPS.len(), 16);
        assert_eq!(CHAT_TOASTS.len(), 8);
        assert!(!TITLE.is_empty());
    }
}
