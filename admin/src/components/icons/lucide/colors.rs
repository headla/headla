//! Colours for collections: the palette and checking a typed colour.
use crate::i18n::{key, text};

/// (name, `#rrggbb`) the picker offers.
pub const PALETTE: [(&str, &str); 9] = [
    (key!("components-lucide-teal"), "#0E9F8E"),
    (key!("common-blue"), "#1971C2"),
    (key!("common-violet"), "#6741D9"),
    (key!("components-lucide-pink"), "#D6336C"),
    (key!("common-red"), "#E03131"),
    (key!("common-orange"), "#E8590C"),
    (key!("components-lucide-yellow"), "#F08C00"),
    (key!("common-green"), "#2B8A3E"),
    (key!("common-gray"), "#495057"),
];

/// Is `s` a colour written as `#rrggbb`?
pub fn valid_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// What was typed as `#RRGGBB`: a missing `#` is added, letters are upper-cased.
/// None when it is not a colour.
pub fn normalize(s: &str) -> Option<String> {
    let t = s.trim();
    let with = if t.starts_with('#') {
        t.to_string()
    } else {
        format!("#{t}")
    };
    valid_hex(&with).then(|| with.to_uppercase())
}

/// The palette name of a colour, if it is one of the palette's.
pub fn name_of(color: &str) -> Option<String> {
    PALETTE
        .iter()
        .find(|(_, c)| c.eq_ignore_ascii_case(color))
        .map(|(n, _)| text(n, &[]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_colours_are_checked_and_cleaned() {
        assert!(valid_hex("#0E9F8E"));
        assert!(!valid_hex("0E9F8E"));
        assert!(!valid_hex("#0E9F8"));
        assert_eq!(normalize(" 0e9f8e "), Some("#0E9F8E".into()));
        assert_eq!(normalize("#abc123"), Some("#ABC123".into()));
        assert_eq!(normalize("teal"), None);
        assert_eq!(normalize(""), None);
    }

    #[test]
    fn the_palette_is_valid_and_has_names() {
        assert!(PALETTE.iter().all(|(_, c)| valid_hex(c)));
        assert_eq!(name_of("#0e9f8e"), Some("Teal".to_string()));
        assert_eq!(name_of("#123456"), None);
    }
}
