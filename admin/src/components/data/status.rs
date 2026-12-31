//! The badge of every status-like value (an action of the activity list, a state of content, a user, a token or a job) and the
//! registry of its labels. The badge holds no label of a feature: each feature registers its own table ([`register_labels`]). Each
//! value has one readable label, one colour and one icon, so a badge never says the raw code and the same value looks the same on every page. The raw code stays in the right panel and in the
//! API. Colour is never the only sign: every badge has its icon and its words (WCAG 2.2 SC 1.4.1).
//!
//! A badge column is as wide as the longest label it can show ([`badge_width`]), worked out from
//! the labels, so no label is cut and the column does not change when the data does.

use super::text_width::{widest, BADGE};
use crate::components::lucide::Lucide;
use dioxus::prelude::*;
use std::sync::Mutex;

/// How a value is shown.
#[derive(Clone, PartialEq, Debug)]
pub struct Label {
    pub text: String,
    /// The badge colour class ("green", "red", … or "" for grey).
    pub colour: &'static str,
    /// The name of a Lucide icon.
    pub icon: &'static str,
}

/// One value a feature labels: code, label (a message key or a fixed text), colour, icon.
pub type Entry = (&'static str, &'static str, &'static str, &'static str);

/// The tables the features have registered, in the order they came (the first entry of a code wins).
static REGISTERED: Mutex<Vec<&'static [Entry]>> = Mutex::new(Vec::new());

/// A feature registers the labels of the values it shows (the activity actions, the states of a job, …). The badge keeps no label of its
/// own. Registering the same table again changes nothing, so a page may call it each time it starts.
pub fn register_labels(table: &'static [Entry]) {
    if let Ok(mut all) = REGISTERED.lock() {
        if !all.iter().any(|t| std::ptr::eq(*t, table)) {
            all.push(table);
        }
    }
}

/// The tables the features have registered so far: the one list the checks of the labels run over (`app/labels_tests.rs`), so a table
/// a feature registers is checked without anyone adding it to a test.
#[cfg(test)]
pub fn registered() -> Vec<&'static [Entry]> {
    REGISTERED.lock().map(|all| all.clone()).unwrap_or_default()
}

/// The entry of `code` in the registered tables.
fn entry_of(code: &str) -> Option<Entry> {
    let all = REGISTERED.lock().ok()?;
    all.iter()
        .flat_map(|t| t.iter())
        .find(|e| e.0 == code)
        .copied()
}

/// "some_new_code" as "Some new code" for a value nobody gave a label.
fn spoken(code: &str) -> String {
    let words = code.replace(['_', '-'], " ");
    let mut chars = words.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

/// The label, colour and icon of `code`. A value without an entry is shown readably, in the accent colour.
pub fn label_of(code: &str) -> Label {
    match entry_of(code) {
        Some((_, text, colour, icon)) => Label {
            text: crate::i18n::text(text, &[]),
            colour,
            icon,
        },
        None => Label {
            text: spoken(code),
            colour: "accent",
            icon: "circle-dashed",
        },
    }
}

/// Padding and frame (10 + 1 px on each side, issue #407), icon and gap of a badge, plus the cell's own padding.
const CHROME_PX: f64 = 11.0 + 11.0 + 12.0 + 5.0 + 24.0;

/// The width a column needs for the longest label of `codes`, never cut.
pub fn badge_width(codes: &[&str]) -> u32 {
    let labels: Vec<String> = codes.iter().map(|c| label_of(c).text).collect();
    let longest = widest(&labels, BADGE);
    (longest + CHROME_PX).ceil() as u32
}

/// A badge: icon and label in the colour of the value.
#[component]
pub fn StatusBadge(
    code: String,
    #[props(default)] testid: String,
    /// The words to show instead of the label of `code` (the text of a choice a person wrote for their own field).
    #[props(default)]
    text: Option<String>,
) -> Element {
    let label = label_of(&code);
    let shown = text.unwrap_or(label.text);
    rsx! {
        span { class: "badge {label.colour}", "data-code": "{code}", "data-testid": "{testid}",
            Lucide { name: label.icon.to_string(), size: 12 }
            "{shown}"
        }
    }
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
