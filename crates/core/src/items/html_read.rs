//! Reading the text of rich text as tags and text, for the sanitiser (`html.rs`): the tag that starts
//! at a `<` (its name, whether it closes, the value of `href`), the end of an element whose content is
//! dropped, entities and the check of an address. Nothing here writes markup.

use super::html::SCHEMES;

/// A tag read from the text.
pub(super) struct Tag {
    pub name: String,
    pub closing: bool,
    /// The value of `href`, as written (before any decoding).
    pub href: Option<String>,
    /// The value of `target`, as written (only a link has one kept).
    pub target: Option<String>,
}

/// Escape text (and an attribute value): `&`, `<`, `>` and `"`.
pub(super) fn escape(c: char, out: &mut String) {
    match c {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        other => out.push(other),
    }
}

/// How many characters of `rest` (which starts after `&`) make a well-formed entity such as `amp;`,
/// `#60;` or `#x3c;`; 0 when it is not one.
pub(super) fn entity_len(rest: &[char]) -> usize {
    let digits = |from: usize, ok: fn(&char) -> bool, max: usize| {
        let n = rest[from..].iter().take_while(|c| ok(c)).count();
        (n >= 1 && n <= max && rest.get(from + n) == Some(&';')).then_some(from + n + 1)
    };
    let found = match rest.first() {
        Some('#') if matches!(rest.get(1), Some('x' | 'X')) => {
            digits(2, char::is_ascii_hexdigit, 6)
        }
        Some('#') => digits(1, char::is_ascii_digit, 7),
        Some(c) if c.is_ascii_alphabetic() => digits(0, char::is_ascii_alphanumeric, 31),
        _ => None,
    };
    found.unwrap_or(0)
}

/// The value of the attribute `wanted` in the text between the name of a tag and its end.
fn attr_of(attrs: &str, wanted: &str) -> Option<String> {
    let chars: Vec<char> = attrs.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/') {
            i += 1;
        }
        let start = i;
        while i < chars.len() && !chars[i].is_whitespace() && chars[i] != '=' && chars[i] != '/' {
            i += 1;
        }
        let name: String = chars[start..i]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if chars.get(i) != Some(&'=') {
            continue;
        }
        i += 1;
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        let value: String = match chars.get(i) {
            Some(q @ ('"' | '\'')) => {
                let from = i + 1;
                i = from;
                while i < chars.len() && chars[i] != *q {
                    i += 1;
                }
                let v = chars[from..i.min(chars.len())].iter().collect();
                i += 1;
                v
            }
            _ => {
                let from = i;
                while i < chars.len() && !chars[i].is_whitespace() {
                    i += 1;
                }
                chars[from..i].iter().collect()
            }
        };
        if name == wanted {
            return Some(value);
        }
    }
    None
}

/// An address that may be a link: it begins with a scheme of the list, read the way a browser reads
/// it (leading and inner white space and control characters do not count). Anything that does not
/// begin with one, an entity in the scheme included, is no link.
pub(super) fn safe_href(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect();
    let lower = cleaned.to_ascii_lowercase();
    SCHEMES
        .iter()
        .any(|s| lower.starts_with(s))
        .then_some(cleaned)
}

/// Read the tag that starts at `chars[at]` (a `<`): the tag and the index after its `>`, or None when
/// the `<` does not start a tag (it is then text).
pub(super) fn read_tag(chars: &[char], at: usize) -> Option<(Tag, usize)> {
    let mut i = at + 1;
    let closing = chars.get(i) == Some(&'/');
    if closing {
        i += 1;
    }
    if !chars.get(i).is_some_and(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let start = i;
    while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '-') {
        i += 1;
    }
    let name: String = chars[start..i]
        .iter()
        .collect::<String>()
        .to_ascii_lowercase();
    let attrs_from = i;
    let mut quote: Option<char> = None;
    while i < chars.len() {
        match (quote, chars[i]) {
            (None, '>') => break,
            (None, q @ ('"' | '\'')) => quote = Some(q),
            (Some(q), c) if c == q => quote = None,
            _ => {}
        }
        i += 1;
    }
    let attrs: String = chars[attrs_from..i.min(chars.len())].iter().collect();
    let link = !closing && name == "a";
    let href = link.then(|| attr_of(&attrs, "href")).flatten();
    let target = link.then(|| attr_of(&attrs, "target")).flatten();
    Some((
        Tag {
            name,
            closing,
            href,
            target,
        },
        (i + 1).min(chars.len() + 1),
    ))
}

/// The index after the end tag that closes `name` (or the end of the text), for an element whose
/// content is dropped.
pub(super) fn skip_content(chars: &[char], from: usize, name: &str) -> usize {
    let needle: Vec<char> = format!("</{name}").chars().collect();
    let mut i = from;
    while i < chars.len() {
        if chars[i] == '<' && i + needle.len() <= chars.len() {
            let same = chars[i..i + needle.len()]
                .iter()
                .zip(&needle)
                .all(|(a, b)| a.to_ascii_lowercase() == *b);
            let after = chars.get(i + needle.len());
            if same && after.is_none_or(|c| c.is_whitespace() || *c == '>' || *c == '/') {
                return chars[i..]
                    .iter()
                    .position(|c| *c == '>')
                    .map_or(chars.len(), |p| i + p + 1);
            }
        }
        i += 1;
    }
    chars.len()
}
