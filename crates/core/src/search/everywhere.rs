//! The project-wide search (issue #29, `GET /search`) as plain data: how many hits each collection gives, a hit (the key, the title and a line of
//! the text where another field matched) and a group of hits of one collection. The rows come from the ordinary read of each collection, so the
//! grants, the column grants and the row policies of the caller decide what is found; nothing here reads a database.

use crate::error::{ApiError, ApiResult};
use serde_json::Value;

/// The hits of one collection when the request does not say.
pub const PER_COLLECTION: usize = 5;
/// The most hits of one collection a request may ask for.
pub const MOST_PER_COLLECTION: usize = 20;
/// The characters a snippet keeps on each side of its match.
pub const AROUND: usize = 40;
/// The most characters of the title of a hit, the `…` of a cut title included.
pub const TITLE: usize = 200;

/// The `limit` of a request (hits of each collection): [`PER_COLLECTION`] when left out, else a whole number from 1 to [`MOST_PER_COLLECTION`].
pub fn per_collection(raw: Option<&str>) -> ApiResult<usize> {
    let Some(raw) = raw else {
        return Ok(PER_COLLECTION);
    };
    raw.parse::<usize>()
        .ok()
        .filter(|n| (1..=MOST_PER_COLLECTION).contains(n))
        .ok_or_else(|| {
            ApiError::invalid_query(format!(
                "The limit of a search is a whole number from 1 to {MOST_PER_COLLECTION}."
            ))
        })
}

/// One item found: its key, the text that names it (at most [`TITLE`] characters), and the line around a match the title does not show (None
/// when it does).
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub key: Value,
    pub title: String,
    pub snippet: Option<String>,
}

/// The hits of one collection, best first, and how many of its items match in all.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub collection: String,
    pub matching: i64,
    pub hits: Vec<Hit>,
}

fn folded(text: &str) -> Vec<char> {
    text.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

/// Where the first term found in `chars` starts and how long it is (in characters).
fn first_match(chars: &[char], terms: &[String]) -> Option<(usize, usize)> {
    let low = folded(&chars.iter().collect::<String>());
    terms
        .iter()
        .map(|t| folded(t))
        .filter(|n| !n.is_empty() && n.len() <= low.len())
        .filter_map(|n| {
            (0..=low.len() - n.len())
                .find(|&at| low[at..].starts_with(&n))
                .map(|at| (at, n.len()))
        })
        .min()
}

/// The text around the first match of a term, `around` characters on each side widened to whole words, with `…` where text was left out; None when
/// no term is in the text. Each side widens by at most `around` more characters and is then cut inside the word, so the length of a snippet has a
/// limit whatever the text holds.
pub fn snippet(text: &str, terms: &[String], around: usize) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let (at, len) = first_match(&chars, terms)?;
    let near = at.saturating_sub(around);
    let first = near.saturating_sub(around);
    let start = chars[first..near]
        .iter()
        .rposition(|c| c.is_whitespace())
        .map_or(first, |space| first + space + 1);
    let near = (at + len + around).min(chars.len());
    let last = (near + around).min(chars.len());
    let end = chars[near..last]
        .iter()
        .position(|c| c.is_whitespace())
        .map_or(last, |space| near + space);
    let body: String = chars[start..end].iter().collect();
    let before = if start > 0 { "… " } else { "" };
    let after = if end < chars.len() { " …" } else { "" };
    Some(format!("{before}{}{after}", body.trim()))
}

fn text_of(v: &Value) -> Option<String> {
    let text = match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let trimmed = text.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// The part of `text` a title shows: all of it up to [`TITLE`] characters, else its start; and whether text was left out.
fn shown_part(text: &str) -> (&str, bool) {
    if text.chars().nth(TITLE).is_none() {
        return (text, false);
    }
    let end = text.char_indices().nth(TITLE - 1).map_or(0, |(at, _)| at);
    (text[..end].trim_end(), true)
}

/// A hit from a row the read gave: named by `title` (the key when the item has no title), cut to [`TITLE`] characters. Unless the title as
/// shown holds every term (a cut title) or at least one of them (an uncut one), it has a snippet of the first of `texts` (the searchable text
/// fields) that holds a term the title does not show: the title field, whose match can lie behind the cut, then the others in their order. When
/// the title shows some term, the snippets look only for the terms it hides; with no title, or none shown, they look for all terms.
pub fn hit(row: &Value, title: Option<&str>, texts: &[String], terms: &[String]) -> Hit {
    let key = row.get("id").cloned().unwrap_or(Value::Null);
    let named = title.and_then(|t| row.get(t)).and_then(text_of);
    let has_title = named.is_some();
    let whole = named.or_else(|| text_of(&key)).unwrap_or_default();
    let (shown, cut) = shown_part(&whole);
    // A cut title shows a match only when every term is in its shown part; the terms it hides get the line of the title field.
    let hidden: Vec<String> = terms
        .iter()
        .filter(|t| snippet(shown, std::slice::from_ref(t), 0).is_none())
        .cloned()
        .collect();
    let title_matches = has_title
        && if cut {
            hidden.is_empty()
        } else {
            hidden.len() < terms.len()
        };
    let others_terms = if has_title { hidden.as_slice() } else { terms };
    let (own, others): (Vec<_>, Vec<_>) = texts.iter().partition(|f| Some(f.as_str()) == title);
    let snippet = own
        .into_iter()
        .map(|f| (f, hidden.as_slice()))
        .chain(others.into_iter().map(|f| (f, others_terms)))
        .filter(|_| !title_matches)
        .filter_map(|(f, ts)| row.get(f).and_then(Value::as_str).map(|t| (t, ts)))
        .find_map(|(t, ts)| snippet(t, ts, AROUND));
    let mark = if cut { "…" } else { "" };
    Hit {
        key,
        title: format!("{shown}{mark}"),
        snippet,
    }
}

#[cfg(test)]
#[path = "everywhere_tests.rs"]
mod tests;
