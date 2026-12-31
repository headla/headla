//! The words the server writes itself, in the language of the reader (issue #239): one catalogue for each language in
//! `crates/core/locales/<tag>.ftl` (English is the source), found by the build script, so the server speaks exactly the
//! languages of the admin and a new one is a file. A reader's language is picked from `Accept-Language` ([`negotiate`]); a
//! message that a language lacks, or one the server builds from names, is English. The problem types (`problems`), the
//! built-in roles, the help of the fields Headla makes and the names of the filter operators (`builtin`) are translated.

pub mod builtin;
mod catalogue;
pub mod problems;

use crate::net::accept::qvalue;
use catalogue::Catalogue;
use std::collections::BTreeMap;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// The language every message has, and the one a reader gets when no language of theirs is known.
pub const ENGLISH: &str = "en";

fn catalogues() -> &'static BTreeMap<&'static str, Catalogue> {
    static ALL: OnceLock<BTreeMap<&'static str, Catalogue>> = OnceLock::new();
    ALL.get_or_init(|| {
        FILES
            .iter()
            .map(|(tag, text)| (*tag, Catalogue::parse(text)))
            .collect()
    })
}

/// Every language the server writes in, in tag order.
pub fn tags() -> Vec<&'static str> {
    catalogues().keys().copied().collect()
}

/// The message `key` as language `tag` writes it (with its placeholders), when that language has it.
pub fn message(tag: &str, key: &str) -> Option<&'static str> {
    catalogues().get(tag)?.get(key)
}

/// Every key of language `tag`, in order.
pub fn keys(tag: &str) -> Vec<&'static str> {
    catalogues()
        .get(tag)
        .map(Catalogue::keys)
        .unwrap_or_default()
}

/// The message `key` in language `tag`, else in English, with each `{ $name }` filled from `args`; None when even English
/// lacks it.
pub fn text(tag: &str, key: &str, args: &[(&str, &str)]) -> Option<String> {
    let raw = message(tag, key).or_else(|| message(ENGLISH, key))?;
    Some(args.iter().fold(raw.to_string(), |out, (name, value)| {
        out.replace(&format!("{{ ${name} }}"), value)
    }))
}

/// The language of the server that best fits an `Accept-Language` header (RFC 9110, section 12.5.4): the known tag with the
/// highest weight, a regional tag (`ar-EG`) counting as its language; a weight of 0 means "not this one", and an entry
/// whose weight is not a valid one is skipped. English when none
/// is known.
pub fn negotiate(header: &str) -> &'static str {
    let mut best: Option<(f32, &'static str)> = None;
    for part in header.split(',') {
        let mut pieces = part.split(';');
        let wanted = pieces.next().unwrap_or("").trim();
        let weight = match pieces.find_map(|p| p.trim().strip_prefix("q=")) {
            None => Some(1.0),
            Some(q) => qvalue(q.trim()),
        };
        let (Some(weight), Some(tag)) = (weight, known(wanted)) else {
            continue;
        };
        if weight > 0.0 && best.is_none_or(|(w, _)| weight > w) {
            best = Some((weight, tag));
        }
    }
    best.map_or(ENGLISH, |(_, tag)| tag)
}

/// The tag of the server's language that `wanted` names: itself or its language, case ignored.
fn known(wanted: &str) -> Option<&'static str> {
    let primary = wanted.split(['-', '_']).next().unwrap_or("");
    let find = |t: &str| {
        tags()
            .into_iter()
            .find(|k| !t.is_empty() && k.eq_ignore_ascii_case(t))
    };
    find(wanted).or_else(|| find(primary))
}

/// "`<tag>`: `<code>`" for each problem code whose title a language lacks, as `lookup` (tag, key) finds the messages: the
/// check that holds every language of the admin to every problem code.
pub fn missing_problems(lookup: &dyn Fn(&str, &str) -> Option<&'static str>) -> Vec<String> {
    tags()
        .into_iter()
        .flat_map(|tag| {
            crate::CODES
                .iter()
                .filter(move |code| lookup(tag, &problems::title_key(code)).is_none())
                .map(move |code| format!("{tag}: {code}"))
        })
        .collect()
}

#[cfg(test)]
#[path = "i18n_tests.rs"]
mod tests;
