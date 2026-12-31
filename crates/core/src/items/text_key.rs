//! The key of an item in a collection of the `text` ID type (issue #509): a short text the person gives when the item is made, for
//! example a slug or a code. The rule keeps every key readable as a path segment and never confused with the other kinds of key:
//! 1 to 64 characters, only ASCII letters, digits, `-` and `_`, starting with a letter, not a UUID and not `new` (the address of the
//! New item page). A text key is never a whole number (it starts with a letter) or a UUID, so the text of any key names one kind.
//! It is kept inline (no heap), so a [`crate::Key`] stays a plain copyable value.

use std::fmt;

/// The longest text key, in characters.
pub const MAX_LEN: usize = 64;

/// A checked text key.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TextKey {
    // The characters, padded with zero bytes; ASCII only, so a byte is a character and the padding sorts before any character.
    bytes: [u8; MAX_LEN],
    len: u8,
}

/// What a text key may be, in words for an error message.
pub const RULE: &str = "1 to 64 letters, digits, - or _, starting with a letter";

impl TextKey {
    /// The text as a key, or None when it breaks the rule.
    pub fn new(text: &str) -> Option<TextKey> {
        let first = text.chars().next()?;
        let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let ok = first.is_ascii_alphabetic()
            && text.len() <= MAX_LEN
            && text.chars().all(allowed)
            && text != "new"
            && uuid::Uuid::parse_str(text).is_err();
        if !ok {
            return None;
        }
        let mut bytes = [0u8; MAX_LEN];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        Some(TextKey {
            bytes,
            len: text.len() as u8,
        })
    }

    /// The key as text.
    pub fn as_str(&self) -> &str {
        // Only ASCII is ever stored (`new`), so the bytes are always UTF-8.
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or_default()
    }
}

impl fmt::Display for TextKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for TextKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::{TextKey, MAX_LEN};

    // The closest test is `a_path_segment_is_a_uuid_or_a_number` in `key.rs`; it reads the text of an address as any kind of key, and
    // this is the rule of the text kind alone, which lives in this module.
    #[test]
    fn a_text_key_is_short_plain_and_starts_with_a_letter() {
        for good in ["home", "SKU-001", "about_us", "a", &"x".repeat(MAX_LEN)] {
            assert_eq!(
                TextKey::new(good).map(|k| k.to_string()).as_deref(),
                Some(good)
            );
        }
        let refused = [
            "",
            "12",
            "1st",
            "-home",
            "home page",
            "home/page",
            "café",
            "a.b",
            "new",
            "0190c0de-0000-7000-8000-000000000001",
            "abcdef01-0000-7000-8000-000000000001",
        ];
        for bad in refused {
            assert!(TextKey::new(bad).is_none(), "{bad:?} is not a text key");
        }
        assert!(TextKey::new(&"x".repeat(MAX_LEN + 1)).is_none());
        // A text key debugs as its quoted text, so a failed test shows which key it was.
        assert_eq!(format!("{:?}", TextKey::new("home")), "Some(\"home\")");
    }

    #[test]
    fn text_keys_sort_as_their_text() {
        let mut sorted: Vec<TextKey> = ["b", "a", "ab", "aa"]
            .iter()
            .filter_map(|t| TextKey::new(t))
            .collect();
        sorted.sort();
        let texts: Vec<String> = sorted.iter().map(ToString::to_string).collect();
        assert_eq!(texts, ["a", "aa", "ab", "b"]);
    }
}
