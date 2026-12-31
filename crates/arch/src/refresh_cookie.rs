//! The refresh cookie of a browser session is written in one place (issue #1119): the function that asks `panel_allowed` first, so no
//! sign-in method can open a session of the admin for a person whose roles do not let them use it.
//!
//! A writer uses `cookie::set` (`crates/api/src/http/cookie.rs`): it calls the function, imports it or hands it on; or it names the
//! cookie in a text of its own. Test code is known by what declares it (`crate::gated_code`); this crate is not read.

use crate::comments::without_rust_comments;
use crate::gated_code::{production, scanned, test_only};
use crate::session_version::rust_items;

/// The module that knows the name and the attributes of the cookie.
const COOKIE: &str = "crates/api/src/http/cookie.rs";

/// The API, the only code that sets headers of an answer.
const API: &str = "crates/api/src/";

/// A function of the API that writes the refresh cookie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Writer {
    /// `path:line name`.
    pub at: String,
    /// It asks `panel_allowed` before it writes.
    pub asks: bool,
}

/// Does `list`, the text after a `::`, name the function `set` (alone, or in braces)?
fn names_set(list: &str) -> bool {
    let end = if list.starts_with('{') { '}' } else { ';' };
    let named = list.split(end).next().unwrap_or(list);
    let mut words = named.split(|c: char| !(c.is_alphanumeric() || c == '_'));
    if list.starts_with('{') {
        words.any(|word| word == "SET")
    } else {
        words.next() == Some("SET")
    }
}

/// Where `text` (as [`rust_items`] writes it, upper case) first writes the cookie.
fn first_write(text: &str) -> Option<usize> {
    let used = text
        .match_indices("COOKIE::")
        .find(|(at, found)| names_set(&text[at + found.len()..]))
        .map(|(at, _)| at);
    [used, text.find("HEADLA_REFRESH")]
        .into_iter()
        .flatten()
        .min()
}

/// The functions of `sources` that write the refresh cookie, in the order of the files; what stands before the first function of a
/// file (its imports) is named `the_head_of_the_file`.
pub fn writers(sources: &[(String, String)]) -> Vec<Writer> {
    let tests = test_only(sources);
    let mut found = Vec::new();
    for (path, text) in sources
        .iter()
        .filter(|(p, _)| p.starts_with(API) && scanned(p, &tests, &[COOKIE]))
    {
        let code = format!(
            "const the_head_of_the_file: () = ();\n{}",
            without_rust_comments(&production(text))
        );
        for item in rust_items(&code) {
            if let Some(at) = first_write(&item.text) {
                found.push(Writer {
                    at: format!("{path}:{} {}", item.line.max(2) - 1, item.name),
                    asks: item.text[..at].contains(".PANEL_ALLOWED("),
                });
            }
        }
    }
    found
}
