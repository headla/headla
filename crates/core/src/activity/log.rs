//! Writing untrusted text to the log safely (OWASP Logging Cheat Sheet, "Attacks on Logs", "Log
//! Injection"; ASVS 5.0.0 V16.4.1; CWE-117). A value that comes from a request (a path, a header, the
//! name of a field in a JSON body, an email that was typed) may hold a line break or an escape
//! character, and written as it is it could start a line that looks like another event, or hide one in a
//! terminal. [`safe`] turns every control character into a visible escape and cuts what is too long, so
//! whatever the log formatter does, one event stays one line.

/// The longest text one log field holds.
pub const MAX_LOG_TEXT: usize = 200;

/// `text` as one safe line: control characters, the Unicode line and paragraph separators and the
/// delete character become `\n`, `\r`, `\t` or `\u{..}`; a backslash is doubled, so an escape that was
/// written cannot be mistaken for one that was made here; the text is cut at [`MAX_LOG_TEXT`]
/// characters with `…` added.
pub fn safe(text: &str) -> String {
    safe_to(text, MAX_LOG_TEXT)
}

/// [`safe`] with the limit `most`, for a text that says more than one value does (the cause of a server error).
pub fn safe_to(text: &str, most: usize) -> String {
    let mut out = String::with_capacity(text.len().min(most));
    for (i, c) in text.chars().enumerate() {
        if i == most {
            out.push('…');
            break;
        }
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') => {
                out.push_str(&format!("\\u{{{:x}}}", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_with_cr_lf_and_an_escape_character_stays_one_line_and_shows_what_it_was() {
        let forged = "admin\r\n2026-11-26T10:00:00Z WARN headla::security: event=\"authz_fail\" actor=\"root\"\u{1b}[31m";
        let shown = safe(forged);
        assert!(
            !shown.contains('\n') && !shown.contains('\r') && !shown.contains('\u{1b}'),
            "{shown:?}"
        );
        assert!(shown.starts_with("admin\\r\\n2026"), "{shown}");
        assert!(shown.contains("\\u{1b}[31m"), "{shown}");
    }

    #[test]
    fn other_control_and_separator_characters_are_escaped_and_ordinary_text_is_kept() {
        assert_eq!(safe("Ünïcode ✓ and spaces"), "Ünïcode ✓ and spaces");
        assert_eq!(
            safe("a\u{0}b\u{7f}c\u{85}d\u{2028}e\u{2029}f"),
            "a\\u{0}b\\u{7f}c\\u{85}d\\u{2028}e\\u{2029}f"
        );
        assert_eq!(safe("tab\there"), "tab\\there");
        assert_eq!(
            safe("a\\nb"),
            "a\\\\nb",
            "a typed backslash-n is not a line break"
        );
        assert_eq!(safe(""), "");
    }

    #[test]
    fn long_text_is_cut() {
        let long = "x".repeat(MAX_LOG_TEXT + 50);
        let shown = safe(&long);
        assert_eq!(shown.chars().count(), MAX_LOG_TEXT + 1);
        assert!(shown.ends_with('…'));
        assert_eq!(
            safe(&"y".repeat(MAX_LOG_TEXT)).chars().count(),
            MAX_LOG_TEXT
        );
        assert_eq!(safe_to("a\nbc", 3), "a\\nb…", "a limit of its own");
    }
}
