//! The hard-coded text rule (issue #21): the text a person reads in the admin is written as `t!("key")` and lives in
//! `admin/locales/en.ftl`, never as a literal in a component. A literal counts as visible text when it is a text node of
//! `rsx!`, the value of an attribute that holds words (`label`, `title`, `placeholder`, ...), or a sentence (a capital letter
//! followed by a small one, or words around a `{placeholder}`). Offenders that are not words for a reader (a proper noun, an
//! id) are listed in `baselines/hardcoded-text.txt`; the list can only shrink.

use std::collections::BTreeSet;

/// The attributes whose value is words for a reader.
const TEXT_ATTRS: [&str; 20] = [
    "label",
    "title",
    "placeholder",
    "description",
    "subtitle",
    "text",
    "empty",
    "hint",
    "noun",
    "nouns",
    "message",
    "aria-label",
    "aria_label",
    "alt",
    "confirm_label",
    "help",
    "tooltip",
    "heading",
    "caption",
    "summary",
];

/// Folders that hold no text for the reader: the translated catalogue code, the browser layer and the component gallery
/// (a developer page of sample data).
const SKIP: [&str; 3] = [
    "admin/src/i18n/",
    "admin/src/platform/",
    "admin/src/features/gallery/",
];

/// A string literal of the source: where it is and what it says (as written).
struct Lit {
    start: usize,
    end: usize,
    value: String,
}

/// The string literal that starts at `start`: up to the next quote that no backslash stands before, or to the end of the source.
fn literal_at(src: &str, start: usize) -> Lit {
    let rest = &src[start..];
    let mut escaped = false;
    let mut close = rest.len();
    for (n, c) in rest.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if c == '"' {
            close = n;
            break;
        } else {
            escaped = c == '\\';
        }
    }
    Lit {
        start,
        end: src.len().min(start + close + 1),
        value: rest[1..close].to_string(),
    }
}

/// The byte after a character ('a', '…') that starts at `start`; `None` for a lifetime ('a) and for an escape ('\n'), of which only the
/// quote is passed over.
fn after_char(src: &str, start: usize) -> Option<usize> {
    let mut chars = src[start..].chars().skip(1);
    let (c, quote) = (chars.next()?, chars.next()?);
    (quote == '\'').then(|| start + c.len_utf8() + 2)
}

/// The string literals outside comments, in order (raw strings and characters are skipped). It reads the source a character at a time and
/// passes over the ones before `next`, so it never stops inside a character of several bytes and always reaches the end.
fn literals(src: &str) -> Vec<Lit> {
    let (mut out, mut next) = (vec![], 0);
    for (i, c) in src.char_indices() {
        let rest = &src[i..];
        if i < next {
            continue;
        } else if rest.starts_with("//") {
            next = rest.find('\n').map_or(src.len(), |n| i + n);
        } else if rest.starts_with("/*") {
            next = rest.find("*/").map_or(src.len(), |n| i + n + 2);
        } else if c == '"' {
            let lit = literal_at(src, i);
            next = lit.end;
            out.push(lit);
        } else if c == '\'' {
            next = after_char(src, i).unwrap_or(next);
        }
    }
    out
}

/// The spans of the `rsx! { .. }` bodies.
fn rsx_spans(src: &str, lits: &[Lit]) -> Vec<(usize, usize)> {
    let mut spans = vec![];
    for (at, _) in src.match_indices("rsx!") {
        let rest = &src[at + 4..];
        let Some(open) = rest
            .find(['{', '('])
            .filter(|n| rest[..*n].trim().is_empty())
        else {
            continue;
        };
        let (start, mut depth, mut i) = (at + 4 + open, 0i32, at + 4 + open);
        while i < src.len() {
            if let Some(l) = lits.iter().find(|l| l.start <= i && i < l.end) {
                i = l.end;
                continue;
            }
            match src.as_bytes()[i] {
                b'{' | b'(' => depth += 1,
                b'}' | b')' => depth -= 1,
                _ => {}
            }
            i += 1;
            if depth == 0 {
                break;
            }
        }
        spans.push((start, i));
    }
    spans
}

/// The words of a literal without its `{placeholders}`.
fn words(value: &str) -> String {
    let (mut out, mut depth) = (String::new(), 0);
    for c in value.chars() {
        match c {
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// An id, a path or an address rather than words: one word with a symbol in it, or a start that is not a letter.
fn is_code(value: &str) -> bool {
    let one_word = !value.trim().contains(' ');
    one_word
        && (value.contains(['-', '_', '/', ':', '=', '#', '.', '%', ';', '@'])
            || value.starts_with(|c: char| !c.is_alphanumeric() && c != '{'))
}

/// A sentence: a capital letter and a small one to begin with, or words around a placeholder.
fn is_sentence(value: &str) -> bool {
    let mut chars = value.chars();
    let capital = chars.next().is_some_and(|c| c.is_uppercase())
        && chars.next().is_some_and(|c| c.is_lowercase());
    let around = value.contains('{') && words(value).trim().split(' ').any(|w| w.len() >= 3);
    (capital || around) && !value.contains("::")
}

/// The attribute name written before a literal (`label:` or `"aria-label":`), when the literal is its value.
fn attribute_of(before: &str) -> Option<String> {
    let colon = before.trim_end().strip_suffix(':')?;
    let name: String = colon
        .trim_end_matches('"')
        .chars()
        .rev()
        .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    Some(name.chars().rev().collect())
}

/// The attribute whose value is `if .. { "a" } else { "b" }` (or a `match`), when the literal is one of the branches.
fn attribute_through_branch(before: &str) -> Option<String> {
    // The last 300 bytes, from the start of a character: a dash in the text before may lie across that place (issue #1740).
    let tail = &before[before.floor_char_boundary(before.len().saturating_sub(300))..];
    let at = tail.rfind(": if ").or_else(|| tail.rfind(": match "))?;
    if tail[at..].contains(';') {
        return None;
    }
    attribute_of(&tail[..=at])
}

/// The offenders of the rule in one file: `path: literal` for each text literal.
fn in_file(path: &str, text: &str) -> BTreeSet<String> {
    let src = text.split("#[cfg(test)]").next().unwrap_or("");
    let lits = literals(src);
    let spans = rsx_spans(src, &lits);
    let mut found = BTreeSet::new();
    for l in &lits {
        let v = l.value.replace("{{", "").replace("}}", "");
        if !words(&v).chars().any(char::is_alphabetic) || v.starts_with("http") {
            continue;
        }
        let after = src[l.end..].trim_start();
        if after.starts_with("=>") || (after.starts_with(':') && !after.starts_with("::")) {
            continue;
        }
        let before = &src[..l.start];
        let last = before.trim_end().chars().next_back();
        let in_rsx = spans.iter().any(|(a, b)| *a <= l.start && l.start < *b);
        let attribute = attribute_of(before).or_else(|| attribute_through_branch(before));
        let text_attr = attribute
            .as_deref()
            .is_some_and(|a| TEXT_ATTRS.contains(&a));
        let node = in_rsx
            && attribute.is_none()
            && last.is_none_or(|c| matches!(c, '{' | '}' | ','))
            && !before.trim_end().ends_with("=>");
        if ((node || text_attr) || is_sentence(&v)) && !is_code(&v) {
            found.insert(format!("{path}: {}", l.value));
        }
    }
    found
}

/// Every hard-coded text of the admin sources, as `path: literal`, sorted.
pub fn offenders(sources: &[(String, String)]) -> Vec<String> {
    let mut all = BTreeSet::new();
    for (path, text) in sources {
        let skip = !path.starts_with("admin/src/")
            || path.ends_with("_tests.rs")
            || SKIP.iter().any(|s| path.starts_with(s));
        if !skip {
            all.extend(in_file(path, text));
        }
    }
    all.into_iter().collect()
}
