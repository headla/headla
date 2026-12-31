//! Names of files (issue #3): the name a person gave a file is kept to show, never to store: the stored key is made by the server. A name is cut to
//! a safe length and loses the characters that mean something to a path, a header or a screen (`../`, control characters, quotes), and the name
//! offered for a download is written the way an HTTP header may carry it.

use super::endings::endings;

/// The longest name kept, in characters.
pub const MOST: usize = 120;

/// A name a person may read and a server may repeat: no path, no control characters, no quotes or angle brackets, not empty.
pub fn clean_name(raw: &str) -> String {
    let leaf = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let kept: String = leaf
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '"' | '<' | '>' | ':' | '|' | '?' | '*' | '\u{202e}')
        })
        .collect();
    let kept: String = kept
        .trim_start_matches(|c: char| c == '.' || c.is_whitespace())
        .chars()
        .take(MOST)
        .collect();
    if kept.trim().is_empty() {
        "file".to_string()
    } else {
        kept.trim().to_string()
    }
}

/// `raw` cleaned, with an ending of the type the bytes have (issue #1494): the first of `types` that has [`endings`]. A name with another ending gets
/// the usual one added (`invoice.png.bat` of a text is `invoice.png.bat.txt`), so a saved file never starts as a program. When no type is known, the
/// ending is `bin`.
pub fn fitting_name(raw: &str, types: &[&str]) -> String {
    let known = types.iter().map(|t| endings(t)).find(|e| !e.is_empty());
    let fitting = known.unwrap_or(&["bin"]);
    let name = clean_name(raw);
    // Windows leaves out the dots and spaces at the end of a name.
    let name = name.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    let has = |(_, last): (&str, &str)| fitting.iter().any(|e| last.eq_ignore_ascii_case(e));
    if name.rsplit_once('.').is_some_and(has) {
        return name.to_string();
    }
    let usual = fitting.first().unwrap_or(&"bin");
    let room = MOST.saturating_sub(usual.len() + 1);
    let stem: String = name.chars().take(room).collect();
    format!("{stem}.{usual}")
}

/// A title made of a name: its last ending cut off (`holiday.photo.png` is `holiday.photo`).
pub fn title_of(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.len() <= 5 => stem.to_string(),
        _ => name.to_string(),
    }
}

/// The value of `Content-Disposition` for a file: `inline` for what a browser draws safely, else `attachment`, with the name in both forms
/// (`filename` for old clients, `filename*` for the real one).
pub fn disposition(inline: bool, name: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .filter(|c| !matches!(c, '"' | '\\' | ';' | '%'))
        .collect();
    let encoded: String = name
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect();
    let kind = if inline { "inline" } else { "attachment" };
    format!("{kind}; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
#[path = "name_tests.rs"]
mod tests;
