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
    // nod: Wuthering Waves
    "Out of stamina and out of luck.",
    "Hard pity could not save that landing.",
    "Certified 0-cycle wipeout.",
    "The Pebble Tax has been collected.",
    "The conveyor belt took my dignity.",
    "Nah, I'd bounce. (Did not bounce.)",
    "Copium Glass never holds for long.",
    "Time to blame the ping and run it back.",
];

// Niconico danmaku chat pools (DESIGN 7.3.3). Every line is ASCII and <= 28 chars.

pub const CHAT_AMBIENT: &[&str] = &[
    "www",
    "kusa",
    "888888",
    "W",
    "lets gooo",
    "hi youtube",
    "oshi diff",
    "comfy stream",
    "first time chatter hi",
    "LMAO",
    "clean jump",
    "no scuff today?!",
    "banger bgm",
    "50/50 lost again",
    "saving for next banner",
    "flat DEF energy",
    "wan wan!",
    "pebble tax paid",
    "build more Guts",
    "copium levels rising",
    "wait this is peak",
    "chat is this real",
    "stream lag or skill?",
    "locked in",
    "blue envelope ptsd",
    "0-cycle climb",
];

pub const CHAT_250M: &[&str] = &[
    "250m!!",
    "wait theyre cooking?!",
    "warm up complete",
    "8888",
    "no scuff yet www",
    "debut numbers!",
    "smooth hops",
    "actually playable",
    "keep climbing!",
    "kusa already 250m",
];

pub const CHAT_500M: &[&str] = &[
    "500m!! 888888",
    "drop a hop-boo in chat",
    "halfway to 1k!",
    "W streamer",
    "viewers going up!",
    "my oshi is cracked",
    "no way 500m",
    "clean bounce www",
    "cooking rn",
    "clip that",
];

pub const CHAT_1000M: &[&str] = &[
    "1000M VERIFIED!!",
    "CLIP IT CLIP IT",
    "88888888",
    "PARTNER STREAMER",
    "1K CLUB!!",
    "actual pro gamer?!",
    "WWW",
    "hard pity dodged",
    "chat going crazy",
    "massive W",
];

pub const CHAT_1500M: &[&str] = &[
    "SUNSET ARC!!",
    "pretty sky www",
    "1500m locked in",
    "golden hour buff",
    "anime opening vibes",
    "stay focused!!",
    "888888",
    "no choke pls",
    "peak cinema",
    "my oshi cant miss",
];

pub const CHAT_2500M: &[&str] = &[
    "2500M?! HELLO?!",
    "3am gamer arc",
    "front page trending!",
    "hands shaking rn",
    "88888888",
    // nod: Wuthering Waves
    "infinite stamina arc",
    "unreal movement",
    "CLIP EVERYTHING",
    "s-rank producer skill",
    "WWWWWW",
];

pub const CHAT_3000M: &[&str] = &[
    "NIGHT STREAM VIBES",
    "3000M!! INSANE",
    "dont look down www",
    "starry sky buff",
    "late night zatsudan",
    "88888888",
    "who needs sleep",
    "dark mode unlocked",
    "built different",
    "my heart cant take it",
];

pub const CHAT_5000M: &[&str] = &[
    "5000M WHALE ASCENT!!",
    "ABSOLUTE CINEMA",
    "8888888888",
    "GOLD METEOR ENERGY",
    "HALL OF FAME RUN",
    "I WAS HERE!!",
    "oshi of the year",
    "E6S5 MOVEMENT",
    "WWWWWWWW",
    "actual legend",
];

pub const CHAT_7500M: &[&str] = &[
    "7500M?! NO WAY",
    "WORLD RECORD PACE",
    "is this even legal",
    "8888888888",
    "beyond hard pity",
    "I WAS HERE LIVE",
    "touch grass later",
    "god gamer confirmed",
    "clip the whole VOD",
    "KUSA UNSTOPPABLE",
];

pub const CHAT_NEW_PB: &[&str] = &[
    "NEW PB!! 888888",
    "PERSONAL BEST!!",
    "CLIP IT NOW!!",
    "I WAS HERE",
    "PB DIFF!!",
    "WWWWWW",
    "history made live",
    "beat the record!!",
    "50/50 WON IRL",
    "GOATED RUN",
];

pub const CHAT_SPRING_STREAK: &[&str] = &[
    "BOING BOING www",
    "to the moon!!",
    "hop-boo carried",
    "zipline express!",
    "NYOOM",
    "free elevator kusa",
    "W physics",
    "speedrun strat?!",
    "wheeeee",
];

pub const CHAT_POWER_UP: &[&str] = &[
    "FINAL SPURT!!",
    "free height www",
    "PAY TO WIN kusa",
    "whale diff",
    "NYOOOOM",
    "echo buff active",
    "gold luck!!",
    "zoomies activated",
    "skipping floors!!",
    "W item",
];

pub const CHAT_ENEMY_POP: &[&str] = &[
    "BONK",
    "kusa get popped",
    "banned by mods",
    "clean stomp",
    "flat DEF deleted",
    "no salt allowed",
    "nice shot!",
    "skill check passed",
    "rip bozo www",
];

pub const CHAT_NEAR_DEATH: &[&str] = &[
    "WHOA!!",
    "HEART ATTACK www",
    "CLUTCH SAVE!!",
    "monkaS",
    "not even close kusa",
    "MY HEART STOPPED",
    "calculated (copium)",
    "shield diff!!",
    "50/50 SURVIVED",
    "almost clipped!!",
];

/// Every danmaku pool, for copy checks.
pub const CHAT_POOLS: &[&[&str]] = &[
    CHAT_AMBIENT,
    CHAT_250M,
    CHAT_500M,
    CHAT_1000M,
    CHAT_1500M,
    CHAT_2500M,
    CHAT_3000M,
    CHAT_5000M,
    CHAT_7500M,
    CHAT_NEW_PB,
    CHAT_SPRING_STREAK,
    CHAT_POWER_UP,
    CHAT_ENEMY_POP,
    CHAT_NEAR_DEATH,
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
    for pool in CHAT_POOLS {
        out.extend_from_slice(pool);
    }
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
    fn quip_and_chat_counts() {
        assert_eq!(GAME_OVER_QUIPS.len(), 16);
        assert_eq!(CHAT_AMBIENT.len(), 26);
        assert_eq!(CHAT_SPRING_STREAK.len(), 9);
        assert_eq!(CHAT_ENEMY_POP.len(), 9);
        assert!(!TITLE.is_empty());
    }

    #[test]
    fn chat_lines_are_short_and_unique_per_pool() {
        for pool in CHAT_POOLS {
            for (i, line) in pool.iter().enumerate() {
                assert!(line.len() <= 28, "too long: {line}");
                assert!(!pool[..i].contains(line), "duplicate: {line}");
            }
        }
    }
}
