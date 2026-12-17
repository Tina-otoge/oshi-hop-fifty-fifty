//! Unlockable background catalogue (DESIGN-BACKGROUNDS §2): display order, band names
//! for the Wardrobe preview pill, and the ladder of height stops used by the recipes.

pub const DEFAULT_ID: &str = "sketchbook_page";

/// Wardrobe row order and preview band names (DESIGN-BACKGROUNDS §3).
pub struct BackgroundDef {
    pub id: &'static str,
    pub bands: [&'static str; 4],
}

pub static BACKGROUNDS: &[BackgroundDef] = &[
    BackgroundDef {
        id: "sketchbook_page",
        bands: ["PAPER", "SUNSET", "NIGHT STREAM", "COSMIC WHALE"],
    },
    BackgroundDef {
        id: "shrine_stairs",
        bands: [
            "MORNING MIST",
            "EVENING BELL",
            "LANTERN NIGHT",
            "FOX-FIRE REALM",
        ],
    },
    BackgroundDef {
        id: "city_pop_rooftop",
        bands: [
            "AFTER SCHOOL",
            "CITY POP SUNSET",
            "NEON NIGHT",
            "ABOVE THE CLOUDS",
        ],
    },
    BackgroundDef {
        id: "manga_final_chapter",
        bands: ["CHAPTER ONE", "FLASHBACK", "DRAMATIC SPREAD", "COLOR COVER"],
    },
    BackgroundDef {
        id: "dome_tour_finale",
        bands: [
            "OPENING NUMBER",
            "CALL AND RESPONSE",
            "BALLAD CORNER",
            "ENCORE",
        ],
    },
    BackgroundDef {
        id: "streamer_bedroom",
        bands: ["AFTERNOON", "GOLDEN HOUR", "LIGHTS OFF", "4 AM"],
    },
    BackgroundDef {
        id: "server_farm",
        bands: [
            "IDLE HUM",
            "MAINTENANCE WINDOW",
            "RATE-UP LIVE",
            "THE RNG CORE",
        ],
    },
    BackgroundDef {
        id: "hall_of_legends",
        bands: [
            "GOLDEN GATES",
            "ASCENSION",
            "CONSTELLATION THRONE",
            "100% COMPLETE",
        ],
    },
];

pub fn def(id: &str) -> Option<&'static BackgroundDef> {
    BACKGROUNDS.iter().find(|b| b.id == id)
}

/// Resolve an id to a known background, falling back to the sketchbook page.
pub fn static_id(id: &str) -> &'static str {
    def(id).map_or(DEFAULT_ID, |b| b.id)
}

/// Band name for the preview pill; empty for unknown ids.
pub fn band_name(id: &str, band: usize) -> &'static str {
    def(id).map_or("", |b| b.bands[band.min(3)])
}

/// Height (m) where each band starts, matching the `sky_at` lerp windows.
pub const BAND_STARTS: [f32; 4] = [0.0, 1500.0, 3000.0, 5000.0];

/// `(band index, 0..1 step weight)` for `height_m`.
pub fn band_at(height_m: f32) -> (usize, f32) {
    let step = |from: f32| ((height_m - from) / 100.0).clamp(0.0, 1.0);
    let (s1, s2, s3) = (step(1500.0), step(3000.0), step(5000.0));
    let (band, w) = if s3 > 0.0 {
        (3, s3)
    } else if s2 > 0.0 {
        (2, s2)
    } else if s1 > 0.0 {
        (1, s1)
    } else {
        (0, 0.0)
    };
    (band, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_order_matches_the_table() {
        let ids: Vec<&str> = BACKGROUNDS.iter().map(|b| b.id).collect();
        assert_eq!(
            ids,
            vec![
                "sketchbook_page",
                "shrine_stairs",
                "city_pop_rooftop",
                "manga_final_chapter",
                "dome_tour_finale",
                "streamer_bedroom",
                "server_farm",
                "hall_of_legends",
            ]
        );
        assert_eq!(band_name("city_pop_rooftop", 1), "CITY POP SUNSET");
        assert_eq!(band_name("nope", 0), "");
    }

    #[test]
    fn band_windows_lerp_over_100m() {
        assert_eq!(band_at(0.0), (0, 0.0));
        assert_eq!(band_at(1550.0), (1, 0.5));
        assert_eq!(band_at(2500.0), (1, 1.0));
        assert_eq!(band_at(4000.0), (2, 1.0));
        assert_eq!(band_at(9000.0), (3, 1.0));
    }
}
