//! The rules of the global search that need no browser: which key press opens it, how the arrow keys move through the hits (every hit of
//! every group, in the order they are shown) and the page a hit leads to.

use crate::router::Route;
use headla_core::Key;
use headla_wire::search::Group;
use serde_json::Value;

/// Ctrl+K, or ⌘K on a Mac (`command` is Ctrl or the command key held): the shortcut of the global search.
pub fn opens_search(key: &str, command: bool) -> bool {
    command && key.eq_ignore_ascii_case("k")
}

/// The hit after (`down`) or before the one at `from`, going round at the ends; the first (or the last) when none is chosen yet.
pub fn step(from: Option<usize>, len: usize, down: bool) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (from, down) {
        (None, true) => 0,
        (None, false) => len - 1,
        (Some(i), true) => (i + 1) % len,
        (Some(i), false) => (i + len - 1) % len,
    })
}

/// The hit shown as chosen: the one the arrow keys chose, or the first as soon as there are hits (None without hits).
pub fn chosen(active: Option<usize>, len: usize) -> Option<usize> {
    let last = len.checked_sub(1)?;
    Some(active.unwrap_or(0).min(last))
}

/// The hit Enter opens: the chosen one, but only while the hits shown are those of the text in the box (`found` is the text they answer,
/// `typed` the text in the box); while the hits of a newer text are still coming, Enter opens nothing.
pub fn opened(active: Option<usize>, len: usize, found: &str, typed: &str) -> Option<usize> {
    if found.trim() != typed.trim() {
        return None;
    }
    chosen(active, len)
}

fn key_text(key: &Value) -> Option<String> {
    match key {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// Where each hit leads, in the order they are shown: its item, or its details in the media library for a file;
/// None for a key that cannot be read.
pub fn targets(groups: &[Group]) -> Vec<Option<Route>> {
    groups
        .iter()
        .flat_map(|g| g.hits.iter().map(move |h| (g, h)))
        .map(|(g, h)| {
            let key = key_text(&h.key).and_then(|k| Key::read(&k))?;
            Some(Route::item_of(&g.collection, key))
        })
        .collect()
}

/// The query of the results page's address for `text` (`?search=…`; empty for no text), so a reload or Back shows the same search.
pub fn query_of(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        String::new()
    } else {
        format!("?search={}", headla_core::net::percent::encode(text))
    }
}

/// The text an address's query asks the results page for (`query` with or without its `?`); empty when it has none.
pub fn text_of(query: &str) -> String {
    query
        .trim_start_matches('?')
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == "search")
        .map(|(_, v)| headla_core::net::percent::decode(v))
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "logic_tests.rs"]
mod tests;
