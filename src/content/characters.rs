//! One editable text file per oshi, `assets/characters/<id>.ini`, embedded by
//! `build.rs`. Keys: `name`, `archetype`, `blurb` and `reveal` (repeat as
//! `reveal2`, `reveal3`, ... for extra lines). `#` comments carry the franchise
//! nod and are never shown. Player-visible values must be ASCII.

use std::sync::OnceLock;

use super::ini::Ini;

include!(concat!(env!("OUT_DIR"), "/character_files.rs"));

/// Roster order (DESIGN-ROSTER §5): the starter first, then each gacha batch in
/// release order. Adding a file without adding it here hides it from every screen.
pub const ORDER: &[&str] = &[
    "mochi_tan",
    "twin_wan",
    "gnomie_roo",
    "gold_sprint",
    "shore_echo",
    "kuji_ra",
    "hazel_hex",
    "racco",
    "pebbo",
    "sensei_chan",
    "beep_ko",
    "oni_giri",
    "lotl_lulu",
    "momo_lop",
    "shroomi",
    "pump_kin",
    "honey_bun",
    "overtime_oto",
    "vamp_pip",
    "peli_can",
    "chen_ching",
];

/// Extra `revealN` slots accepted from the INI (the first one is `reveal`).
const MAX_REVEALS: usize = 5;

#[derive(Debug, Clone)]
pub struct CharacterDef {
    pub id: &'static str,
    pub name: &'static str,
    pub archetype: &'static str,
    pub blurb: &'static str,
    /// One or more main-menu/gacha lines; `reveal2`... in the file become the rest.
    pub reveals: Vec<&'static str>,
}

impl CharacterDef {
    /// The first reveal line (gacha card, and the fallback bubble line).
    pub fn reveal(&self) -> &'static str {
        self.reveals.first().copied().unwrap_or("")
    }
}

pub fn all() -> &'static [CharacterDef] {
    static ALL: OnceLock<Vec<CharacterDef>> = OnceLock::new();
    ALL.get_or_init(|| {
        ORDER
            .iter()
            .filter_map(|id| {
                let text = text_for(id)?;
                match parse(id, text) {
                    Ok(def) => Some(def),
                    Err(e) => {
                        eprintln!("characters: {e}");
                        None
                    }
                }
            })
            .collect()
    })
}

pub fn get(id: &str) -> Option<&'static CharacterDef> {
    all().iter().find(|c| c.id == id)
}

/// The embedded file for `id`, if `assets/characters/<id>.ini` exists.
pub fn text_for(id: &str) -> Option<&'static str> {
    CHARACTER_FILES
        .iter()
        .find(|(stem, _)| *stem == id)
        .map(|&(_, text)| text)
}

/// Parse and validate one file into process-lifetime strings (parsing runs once,
/// behind `all()`'s `OnceLock`, so the leaks are bounded).
fn parse(id: &'static str, text: &str) -> Result<CharacterDef, String> {
    let ini = Ini::parse(text);
    let value = |key: &str| -> Option<&'static str> {
        let v = ini.get(key)?;
        Some(Box::leak(v.to_owned().into_boxed_str()))
    };
    let required = |key: &str| -> Result<&'static str, String> {
        value(key)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("{id}: missing or empty `{key}`"))
    };
    let mut reveals = vec![required("reveal")?];
    for n in 2..=MAX_REVEALS {
        let key = format!("reveal{n}");
        match value(&key) {
            Some(v) if !v.is_empty() => reveals.push(v),
            _ => break,
        }
    }
    let def = CharacterDef {
        id,
        name: required("name")?,
        archetype: required("archetype")?,
        blurb: required("blurb")?,
        reveals,
    };
    for s in [def.name, def.archetype, def.blurb]
        .into_iter()
        .chain(def.reveals.iter().copied())
    {
        if !s.is_ascii() {
            return Err(format!("{id}: non-ASCII value {s:?}"));
        }
    }
    Ok(def)
}

/// Index of the next reveal line, never `last` when there is another choice.
pub fn pick_reveal(
    reveals: &[&'static str],
    last: Option<usize>,
    rng: &mut crate::rng::Rng,
) -> usize {
    let n = reveals.len();
    if n < 2 {
        return 0;
    }
    let pick = (rng.next_u32() as usize) % n;
    match last {
        // Shift the pick into the other n-1 slots so the repeat is impossible.
        Some(prev) if prev < n && pick == prev => (prev + 1) % n,
        _ => pick,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_order_entry_has_an_ini_with_all_keys() {
        for id in ORDER {
            let text = text_for(id).unwrap_or_else(|| panic!("missing assets/characters/{id}.ini"));
            let def = parse(id, text).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(def.id, *id);
            assert!(!def.reveals.is_empty());
            assert!(def.name.is_ascii() && def.archetype.is_ascii() && def.blurb.is_ascii());
        }
        assert_eq!(all().len(), ORDER.len());
    }

    #[test]
    fn every_file_is_in_the_roster_order() {
        for (stem, _) in CHARACTER_FILES {
            assert!(
                ORDER.contains(stem),
                "assets/characters/{stem}.ini is not in ORDER"
            );
        }
        let mut ids: Vec<&str> = ORDER.to_vec();
        ids.sort_unstable();
        let len = ids.len();
        ids.dedup();
        assert_eq!(len, ids.len(), "duplicate id in ORDER");
    }

    #[test]
    fn reveals_avoid_immediate_repeats() {
        let def = parse(
            "x",
            "name = X\narchetype = Y\nblurb = Z\nreveal = one\nreveal2 = two\n",
        )
        .unwrap();
        assert_eq!(def.reveals, ["one", "two"]);
        let mut rng = crate::rng::Rng::new(3);
        let mut last = 0;
        for _ in 0..50 {
            let next = pick_reveal(&def.reveals, Some(last), &mut rng);
            assert_ne!(next, last);
            last = next;
        }
    }

    #[test]
    fn parse_reports_missing_keys() {
        let err = parse("x", "name = X\nreveal = hi\n").unwrap_err();
        assert!(err.contains("archetype"), "{err}");
        let err = parse("x", "name = X\narchetype = Y\nblurb = Z\n").unwrap_err();
        assert!(err.contains("reveal"), "{err}");
    }
}
