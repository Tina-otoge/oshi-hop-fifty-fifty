//! Minimal hand-rolled INI reader for the optional sidecars (`<stem>.ini`).
//! Deliberately generic and track-agnostic: per-track keys are interpreted by
//! the caller (`tracks`, custom MIDI loading, and later per-character files).
//!
//! Grammar: `key = value` lines, `;`/`#` whole-line comments, trailing
//! ` ; comment` after a value, optional `[section]` headers (ignored), keys
//! case-insensitive. Later duplicate keys win. Anything unparseable is
//! skipped silently; callers decide which keys matter. Files holding a list
//! of records use [`parse_items`].

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Ini {
    entries: Vec<(String, String)>,
}

impl Ini {
    pub fn parse(text: &str) -> Self {
        let mut entries: Vec<(String, String)> = Vec::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty()
                || line.starts_with(';')
                || line.starts_with('#')
                || line.starts_with('[')
            {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            if key.is_empty() {
                continue;
            }
            let value = strip_trailing_comment(value).trim().to_owned();
            entries.retain(|(k, _)| *k != key);
            entries.push((key, value));
        }
        Self { entries }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|(k, _)| k.as_str())
    }
}

/// One `Ini` per `[[name]]` block, in file order. Lines before the first block
/// header are ignored.
pub fn parse_items(text: &str, name: &str) -> Vec<Ini> {
    let header = format!("[[{name}]]");
    let mut blocks: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.trim() == header {
            blocks.push(String::new());
        } else if let Some(block) = blocks.last_mut() {
            block.push_str(line);
            block.push('\n');
        }
    }
    blocks.iter().map(|b| Ini::parse(b)).collect()
}

/// A `;` starts a trailing comment only when whitespace precedes it, so
/// `title = A;B` keeps its semicolon.
fn strip_trailing_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    for i in 1..bytes.len() {
        if bytes[i] == b';' && bytes[i - 1].is_ascii_whitespace() {
            return &value[..i];
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_keys_and_values_with_whitespace_trimmed() {
        let ini = Ini::parse("title = Kunai Commute\n\n  bpm_scale=1.5  \n");
        assert_eq!(ini.get("title"), Some("Kunai Commute"));
        assert_eq!(ini.get("bpm_scale"), Some("1.5"));
        assert_eq!(ini.get("missing"), None);
    }

    #[test]
    fn keys_are_case_insensitive() {
        let ini = Ini::parse("Title = Song\nCHANNEL.9 = drums");
        assert_eq!(ini.get("title"), Some("Song"));
        assert_eq!(ini.get("channel.9"), Some("drums"));
        assert_eq!(ini.get("CHANNEL.9"), Some("drums"));
    }

    #[test]
    fn drops_full_line_comments_and_keeps_sections_harmless() {
        let ini = Ini::parse("; a comment\n# another\n[track]\nid = ninja\n");
        assert_eq!(ini.get("id"), Some("ninja"));
        assert_eq!(ini.get("; a comment"), None);
        assert_eq!(ini.get("[track]"), None);
        assert_eq!(ini.keys().count(), 1);
    }

    #[test]
    fn drops_trailing_comments_but_not_mid_word_semicolons() {
        let ini = Ini::parse("title = Kunai Commute ; late train\nstyle = A;B\n");
        assert_eq!(ini.get("title"), Some("Kunai Commute"));
        assert_eq!(ini.get("style"), Some("A;B"));
    }

    #[test]
    fn later_duplicate_keys_win() {
        let ini = Ini::parse("title = First\ntitle = Second");
        assert_eq!(ini.get("title"), Some("Second"));
        assert_eq!(ini.keys().count(), 1);
    }

    #[test]
    fn splits_item_blocks_in_order() {
        let text = "# header\nignored = 1\n[[item]]\nid = a\n\n[[item]]\nid = b\nk = v\n";
        let items = parse_items(text, "item");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].get("id"), Some("a"));
        assert_eq!(items[0].get("ignored"), None);
        assert_eq!(items[1].get("id"), Some("b"));
        assert_eq!(items[1].get("k"), Some("v"));
    }

    #[test]
    fn tolerates_empty_values_and_broken_lines() {
        let ini = Ini::parse("title =\nnot a key value\n= orphan\nk = v");
        assert_eq!(ini.get("title"), Some(""));
        assert_eq!(ini.get("k"), Some("v"));
        assert_eq!(ini.keys().count(), 2);
    }
}
