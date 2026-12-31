//! The plain parts of formats, as pure functions: a number with its unit, a link that cannot run
//! script, the words of yes and no, a colour of the palette as a badge class. Unit-tested without a
//! browser; the digits of a number are written by `i18n::numbers`.

use crate::i18n::t;
use serde_json::Value;

/// The number with its unit: "12.5 kg" (after) or "€40" and "USD 40" (before: a one-character unit
/// is written close to the number).
pub fn with_unit(number: &str, unit: &str, after: bool) -> String {
    match (unit.is_empty(), after) {
        (true, _) => number.to_string(),
        (false, true) => format!("{number} {unit}"),
        (false, false) if unit.chars().count() == 1 => format!("{unit}{number}"),
        (false, false) => format!("{unit} {number}"),
    }
}

/// The schemes a link may have; anything else (`javascript:`, `data:`, `vbscript:`) is no link.
const SAFE_SCHEMES: [&str; 4] = ["https://", "http://", "mailto:", "tel:"];

/// Where a link goes: the prefix and the value written together, when that is an address with a
/// scheme that cannot run script; None otherwise (the value is then shown as plain text). Spaces and
/// control characters in the value make it no link. The comparison is case-blind and ignores leading
/// spaces and control characters, which browsers skip too.
pub fn link_target(prefix: &str, value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.chars().any(|c| c.is_control() || c == ' ') {
        return None;
    }
    let target = format!("{prefix}{value}");
    let lower = target.to_ascii_lowercase();
    SAFE_SCHEMES
        .iter()
        .any(|s| lower.starts_with(s))
        .then_some(target)
}

/// The words for a boolean: from the options of the format, else "Yes" and "No".
pub fn yes_no(options: &Value, yes: bool) -> String {
    let words: YesNoWords = crate::util::options::read(options);
    let own = if yes { words.yes } else { words.no };
    if !own.is_empty() {
        own
    } else if yes {
        t!("common-yes")
    } else {
        t!("common-no")
    }
}

/// The words of the `yes-no` format and the `toggle` control for a boolean (empty: "Yes" and "No").
#[derive(Default)]
struct YesNoWords {
    yes: String,
    no: String,
}

headla_wire::json_read!(YesNoWords {
    yes: default,
    no: default
});

/// A text cut short after `max` characters (none: never), with "…" right after the last word kept (no space before it), so a cut
/// never ends in the middle of a word when a space is near. The whole text is the tooltip of the cell.
pub fn cut(text: &str, max: Option<u64>) -> String {
    let Some(max) = max.and_then(|m| usize::try_from(m).ok()) else {
        return text.to_string();
    };
    if text.chars().count() <= max {
        return text.to_string();
    }
    let kept: String = text.chars().take(max).collect();
    let at_word = match kept.rfind(char::is_whitespace) {
        Some(space) if space * 3 >= kept.len() * 2 => &kept[..space],
        _ => kept.as_str(),
    };
    format!("{}…", at_word.trim_end())
}

/// The colour name of a value in a map of colours (`{"value": "green"}`), "grey" when it has none.
pub fn colour_of(colors: &serde_json::Map<String, Value>, value: &str) -> String {
    colors
        .get(value)
        .and_then(Value::as_str)
        .unwrap_or("grey")
        .to_string()
}

/// The badge class for a colour of the palette: grey has none.
pub fn badge_class(colour: &str) -> &'static str {
    match colour {
        "green" => "badge green",
        "blue" => "badge blue",
        "orange" => "badge orange",
        "red" => "badge red",
        "violet" => "badge violet",
        _ => "badge",
    }
}

/// The icon of a badge: a colour never stands alone, so each has its own shape as well as the words.
pub fn badge_icon(colour: &str) -> &'static str {
    match colour {
        "green" => "circle-check",
        "blue" => "info",
        "orange" => "clock",
        "red" => "circle-x",
        "violet" => "sparkles",
        _ => "circle",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_unit_stands_after_or_before_the_number() {
        assert_eq!(with_unit("12.5", "kg", true), "12.5 kg");
        assert_eq!(with_unit("40", "€", false), "€40");
        assert_eq!(with_unit("40", "USD", false), "USD 40");
        assert_eq!(with_unit("40", "", true), "40");
    }

    #[test]
    fn a_link_goes_only_to_an_address_that_cannot_run_script() {
        assert_eq!(
            link_target("", "https://example.com/a"),
            Some("https://example.com/a".into())
        );
        assert_eq!(
            link_target("mailto:", "ann@example.com"),
            Some("mailto:ann@example.com".into())
        );
        assert_eq!(
            link_target("https://", "example.com"),
            Some("https://example.com".into())
        );
        assert_eq!(link_target("tel:", "+4930123"), Some("tel:+4930123".into()));
        for bad in [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            "data:text/html,x",
            "vbscript:x",
            "//evil.example",
            "/relative",
            "example.com",
            "",
            "https://a b",
            "https://a\nb",
        ] {
            assert_eq!(link_target("", bad), None, "{bad:?}");
        }
        assert_eq!(
            link_target("", "  https://example.com "),
            Some("https://example.com".into()),
            "spaces around are trimmed"
        );
        assert_eq!(link_target("", "\u{1}javascript:x"), None);
    }

    #[test]
    fn yes_and_no_use_the_words_of_the_field_or_the_usual_ones() {
        assert_eq!(yes_no(&json!({}), true), "Yes");
        assert_eq!(yes_no(&json!({"yes": "Ja", "no": "Nein"}), false), "Nein");
        assert_eq!(yes_no(&json!({"yes": ""}), true), "Yes");
    }

    #[test]
    fn a_long_text_is_cut_at_a_word_with_no_space_before_the_dots() {
        assert_eq!(cut("short", Some(10)), "short");
        assert_eq!(
            cut("A long sentence about nothing", None),
            "A long sentence about nothing"
        );
        assert_eq!(
            cut("A long sentence about nothing", Some(20)),
            "A long sentence…"
        );
        assert_eq!(cut("Supercalifragilistic", Some(5)), "Super…");
        assert_eq!(cut("ab   cdefghij", Some(4)), "ab…");
        assert_eq!(cut("äöüßé", Some(3)), "äöü…", "characters, not bytes");
    }

    #[test]
    fn every_colour_of_the_palette_has_a_class_and_its_own_icon() {
        let colors = ["grey", "green", "blue", "orange", "red", "violet"];
        let mut icons: Vec<&str> = colors.iter().map(|c| badge_icon(c)).collect();
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(icons.len(), colors.len(), "a colour is never the only sign");
        assert_eq!(badge_class("grey"), "badge");
        assert_eq!(badge_class("green"), "badge green");
        assert_eq!(
            colour_of(
                json!({"a": "red"})
                    .as_object()
                    .unwrap_or(&Default::default()),
                "a"
            ),
            "red"
        );
        assert_eq!(colour_of(&Default::default(), "a"), "grey");
    }
}
