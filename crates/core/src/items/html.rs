//! The sanitiser of rich text (OWASP XSS Prevention Cheat Sheet: sanitise user-authored HTML with an
//! allow list). It lives in the core because it runs twice: the server sanitises every value of a rich
//! text field when it is written, and the admin sanitises what it is about to put in the editor again. The text is read as a stream of tags and text, and the output is **rebuilt** from
//! it: only the elements on the list are written, from their names, with no attribute but the
//! address of a link, text is always escaped, comments and everything else are dropped, and
//! elements left open are closed. Nothing of the input is copied as markup, so what is written
//! cannot hold script, an event handler, a style, an image, a frame or a form, and because no
//! element that changes how a browser reads the text that follows (`svg`, `math`, `style`,
//! `template`, `noscript` …) is ever written, the output cannot be turned into something else by a
//! second parse (mutation XSS). An element that cannot stand where it is ends what is open first
//! (`html_nesting.rs`), and formatting goes on after it (`html_writer.rs`, with the points where a browser
//! does more), so a browser reads the nesting that is written. The content of `script`, `style` and the
//! other elements whose text is not text for people is dropped with the element.
//!
//! A maintained library is the usual advice; the one for Rust pulls in crates under a licence
//! (MPL-2.0) that `deny.toml` does not allow, so this is the smaller and stricter thing: a list of
//! twenty elements, written out from scratch, with a test for each known way round. Reading the tags
//! is in `html_read.rs`, writing the output in `html_writer.rs`.

use super::html_read::{entity_len, escape, read_tag, skip_content};
use super::html_writer::Writer;

/// The elements rich text may have (the ones the editor's toolbar makes, and their relatives).
const TAGS: [&str; 20] = [
    "p",
    "br",
    "strong",
    "b",
    "em",
    "i",
    "u",
    "s",
    "del",
    "a",
    "ul",
    "ol",
    "li",
    "h2",
    "h3",
    "h4",
    "blockquote",
    "code",
    "pre",
    "hr",
];

/// Elements whose content is dropped with them.
const DROP_CONTENT: [&str; 17] = [
    "script",
    "style",
    "iframe",
    "object",
    "embed",
    "noscript",
    "template",
    "textarea",
    "title",
    "xmp",
    "plaintext",
    "noembed",
    "noframes",
    "svg",
    "math",
    "head",
    "select",
];

/// The schemes of a link.
pub(super) const SCHEMES: [&str; 4] = ["https://", "http://", "mailto:", "tel:"];

/// How deep elements may nest.
pub(super) const DEPTH: usize = 64;

/// A comment, a doctype or an instruction at `chars[at]` (a `<`): dropped, and the index after it.
fn skip_markup(chars: &[char], at: usize) -> Option<usize> {
    if chars[at..].starts_with(&['<', '!', '-', '-']) {
        let end = (at + 4..chars.len()).find(|&j| chars[j..].starts_with(&['-', '-', '>']));
        return Some(end.map_or(chars.len(), |j| j + 3));
    }
    if matches!(chars.get(at + 1), Some('!' | '?')) {
        let end = (at..chars.len()).find(|&j| chars[j] == '>');
        return Some(end.map_or(chars.len(), |j| j + 1));
    }
    None
}

/// The sanitised HTML of `text`.
pub fn sanitize_html(text: &str) -> String {
    let chars: Vec<char> = text.chars().filter(|c| *c != '\0').collect();
    // Each round goes on with a shorter `rest`, so the loop cannot stand still.
    let (mut writer, mut rest) = (Writer::default(), chars.as_slice());
    while let Some((&c, after)) = rest.split_first() {
        if c != '<' {
            let entity = if c == '&' { entity_len(after) } else { 0 };
            if entity > 0 {
                writer.entity(&rest[..=entity]);
            } else {
                writer.character(c);
            }
            rest = &after[entity..];
            continue;
        }
        if let Some(next) = skip_markup(rest, 0) {
            rest = &rest[next..];
            continue;
        }
        let Some((tag, mut next)) = read_tag(rest, 0) else {
            writer.character(c);
            rest = after;
            continue;
        };
        if tag.closing {
            writer.end(&tag.name);
        } else if TAGS.contains(&tag.name.as_str()) {
            writer.begin(&tag);
        } else if DROP_CONTENT.contains(&tag.name.as_str()) {
            next = skip_content(rest, next, &tag.name);
        }
        // A tag that the text ends in goes on to one after the end.
        rest = rest.get(next..).unwrap_or_default();
    }
    writer.finish()
}

/// `text` written so that HTML shows it as it is, in the words of an element or in an attribute between quotes: the
/// markup characters, `&` and both quotes are escaped (no entity is kept, unlike rich text).
pub fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\'' {
            out.push_str("&#39;");
        } else {
            escape(c, &mut out);
        }
    }
    out
}

#[cfg(test)]
#[path = "html_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "html_nesting_tests.rs"]
mod nesting_tests;

#[cfg(test)]
#[path = "html_fuzz_tests.rs"]
mod fuzz_tests;
