//! Save codes for moving progress between devices (Settings > EXPORT / IMPORT SAVE):
//! `OSHIHOP1:` + unpadded base64 of the deflated compact save JSON. Short enough for a
//! clipboard or a chat message, and found anywhere in a pasted text. Standard base64
//! (`+/`), not base64url: Discord renders `_text_` as italics and drops the underscores.

use super::SaveData;

pub const PREFIX: &str = "OSHIHOP1:";
/// Inflated JSON bigger than this is refused; a full save is a few KiB.
const MAX_JSON: usize = 1 << 20;
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[derive(Debug, PartialEq, Eq)]
pub enum ImportError {
    /// The text holds no `OSHIHOP1:` code.
    NoCode,
    /// A code is there but does not decode to a save.
    Damaged,
}

pub fn export_code(save: &SaveData) -> String {
    let json = serde_json::to_string(save).expect("SaveData always serializes");
    let packed = miniz_oxide::deflate::compress_to_vec(json.as_bytes(), 9);
    let mut out = String::with_capacity(PREFIX.len() + packed.len() * 4 / 3 + 4);
    out.push_str(PREFIX);
    encode(&packed, &mut out);
    out
}

/// Decode the first save code in `text` into a sanitized save.
pub fn import_code(text: &str) -> Result<SaveData, ImportError> {
    let start = text.find(PREFIX).ok_or(ImportError::NoCode)? + PREFIX.len();
    let body: Vec<u8> = text[start..]
        .trim_start()
        .bytes()
        .take_while(|&b| sextet(b).is_some())
        .collect();
    let packed = decode(&body).ok_or(ImportError::Damaged)?;
    let json = miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, MAX_JSON)
        .map_err(|_| ImportError::Damaged)?;
    let json = std::str::from_utf8(&json).map_err(|_| ImportError::Damaged)?;
    SaveData::from_json_str(json).map_err(|_| ImportError::Damaged)
}

fn encode(bytes: &[u8], out: &mut String) {
    for chunk in bytes.chunks(3) {
        let b = |i: usize| u32::from(chunk.get(i).copied().unwrap_or(0));
        let n = (b(0) << 16) | (b(1) << 8) | b(2);
        for i in 0..=chunk.len() {
            out.push(char::from(ALPHABET[(n >> (18 - 6 * i)) as usize & 63]));
        }
    }
}

fn decode(text: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0;
    for &c in text {
        acc = (acc << 6) | u32::from(sextet(c)?);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// Value of one base64 digit; the url-safe `-_` are accepted too.
fn sextet(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progressed_save() -> SaveData {
        let mut s = SaveData {
            money: 12_345,
            best_height_m: 3_210,
            total_runs: 77,
            ..SaveData::default()
        };
        for def in crate::content::ITEMS {
            s.unlock(def.id);
        }
        s.events_seen.insert("money_rush".into(), 4);
        s.sanitize();
        s
    }

    #[test]
    fn base64_round_trips_every_length() {
        let data: Vec<u8> = (0..=255).collect();
        for n in 0..40 {
            let mut s = String::new();
            encode(&data[..n], &mut s);
            assert_eq!(decode(s.as_bytes()).unwrap(), &data[..n]);
        }
    }

    #[test]
    fn a_full_save_round_trips_through_a_code() {
        let save = progressed_save();
        let code = export_code(&save);
        assert!(code.starts_with(PREFIX));
        assert!(code.is_ascii() && !code.contains('_'));
        assert_eq!(import_code(&code).unwrap(), save);
    }

    #[test]
    fn a_full_save_code_fits_a_chat_message() {
        let code = export_code(&progressed_save());
        assert!(code.len() <= 2_000, "{} chars", code.len());
    }

    #[test]
    fn the_code_is_found_inside_a_pasted_message() {
        let save = progressed_save();
        let code = export_code(&save);
        let pasted = format!("my save, have fun:\n`{code}` gl!");
        assert_eq!(import_code(&pasted).unwrap(), save);
        let spaced = code.replacen(PREFIX, &format!("{PREFIX} "), 1);
        assert_eq!(import_code(&spaced).unwrap(), save);
    }

    #[test]
    fn bad_input_is_reported_not_loaded() {
        assert_eq!(import_code("hello"), Err(ImportError::NoCode));
        assert_eq!(import_code(""), Err(ImportError::NoCode));
        assert_eq!(import_code("OSHIHOP1:"), Err(ImportError::Damaged));
        assert_eq!(
            import_code("OSHIHOP1:not+a+save"),
            Err(ImportError::Damaged)
        );
        let code = export_code(&progressed_save());
        let cut = &code[..code.len() / 2];
        assert_eq!(import_code(cut), Err(ImportError::Damaged));
    }
}
