//! What the control check decides from what a page shows (issue #270), as pure code so its tests can feed it a broken control: invalid
//! text that is dropped, changed, unmarked or without a message fails; shown text and stored values are held to the script; the feel
//! has a budget.

use headla::libs::core::presentation::script::Sample;
use serde_json::Value;

/// The slowest input-to-paint time allowed, in milliseconds (the line under which a response to input counts as good).
pub const PAINT_BUDGET_MS: f64 = 200.0;

/// The layout shift allowed while a person types or drags (the line under which a page counts as stable).
pub const SHIFT_BUDGET: f64 = 0.1;

/// What a control shows after text that is not a value was typed and the box was left.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    /// The text the box holds.
    pub held: String,
    /// Is the box (or a part of the field) marked invalid?
    pub marked: bool,
    /// The message the field shows.
    pub message: String,
}

/// What is wrong with a control that was given text that is not a value.
#[derive(Debug, Clone, PartialEq)]
pub enum Fault {
    /// The box is empty: the text is gone.
    Dropped(String),
    /// The box holds something else (the text typed, the text held).
    Changed(String, String),
    /// The text stays, but nothing marks the field invalid.
    Unmarked(String),
    /// The text stays, marked, but no message says what is wrong.
    Silent(String),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fault::Dropped(typed) => write!(f, "{typed:?} was dropped: the box is empty once left"),
            Fault::Changed(typed, held) => write!(f, "{typed:?} was changed to {held:?} once the box was left"),
            Fault::Unmarked(typed) => write!(f, "{typed:?} stays, but the field is not marked invalid"),
            Fault::Silent(typed) => write!(f, "{typed:?} stays, marked, but no message says what is wrong"),
        }
    }
}

/// Invalid text has to stay as typed, marked, with a message: never silently changed or dropped.
pub fn kept_invalid(typed: &str, seen: &Seen) -> Result<(), Fault> {
    if seen.held.trim().is_empty() {
        return Err(Fault::Dropped(typed.into()));
    }
    if seen.held != typed {
        return Err(Fault::Changed(typed.into(), seen.held.clone()));
    }
    match (seen.marked, seen.message.trim().is_empty()) {
        (true, false) => Ok(()),
        (false, _) => Err(Fault::Unmarked(typed.into())),
        (true, true) => Err(Fault::Silent(typed.into())),
    }
}

/// Does the control show `want` (one of its forms separated by `|`, whitespace taken as one space)?
pub fn shown_matches(want: &str, got: &str) -> bool {
    let one_space = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let got = one_space(got);
    want.split('|').any(|form| one_space(form) == got)
}

/// Does the API hold what the script says (JSON text, or one of its forms separated by `|`; `*` in a string stands for any text)?
pub fn stored_matches(want: &str, got: &Value) -> bool {
    want.split('|').any(|form| serde_json::from_str::<Value>(form).is_ok_and(|w| same(&w, got)))
}

/// Does the control show the sample and the API hold what it shows? A sample with as many forms of the one as of the other (either row
/// of a list: `one|two`, `"one"|"two"`) goes form by form, so a control that shows one row and saves the other fails.
pub fn shown_and_stored(want: &Sample, shown: &str, held: &Value) -> bool {
    let (shows, stores): (Vec<&str>, Vec<&str>) = (want.shown.split('|').collect(), want.stored.split('|').collect());
    if shows.len() == stores.len() {
        shows.iter().zip(stores).any(|(s, h)| shown_matches(s, shown) && stored_matches(h, held))
    } else {
        shown_matches(want.shown, shown) && stored_matches(want.stored, held)
    }
}

/// The same JSON, a `*` in a wanted string standing for any text.
fn same(want: &Value, got: &Value) -> bool {
    match (want, got) {
        (Value::String(w), Value::String(g)) => like(w, g),
        (Value::Array(w), Value::Array(g)) => w.len() == g.len() && w.iter().zip(g).all(|(w, g)| same(w, g)),
        (Value::Object(w), Value::Object(g)) => w.len() == g.len() && w.iter().all(|(k, v)| g.get(k).is_some_and(|x| same(v, x))),
        _ => want == got,
    }
}

/// Does `text` fit `pattern`, where `*` is any text (none too)?
fn like(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let [first, middle @ .., last] = parts.as_slice() else {
        return pattern == text;
    };
    let Some(mut rest) = text.strip_prefix(first) else {
        return false;
    };
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

/// A related row read by its name: an object with a `name` (a row) or a `filename` (a file) is that text, a list each of its
/// items.
pub fn by_name(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(by_name).collect()),
        Value::Object(o) => o
            .get("name")
            .or_else(|| o.get("filename"))
            .filter(|n| n.is_string())
            .cloned()
            .unwrap_or_else(|| v.clone()),
        other => other.clone(),
    }
}

/// How a control feels: the slowest input-to-paint time and the layout shift while it was used; for a drag the slowest time from a
/// move of the pointer to the paint after it (None: nothing was dragged).
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct Feel {
    pub worst_ms: f64,
    /// How many inputs of typed text were timed.
    pub inputs: usize,
    pub drag_ms: Option<f64>,
    pub shift: f64,
}

/// Within the budgets, or what is over.
pub fn feel_within(f: &Feel) -> Result<(), String> {
    let mut over = vec![];
    if f.worst_ms > PAINT_BUDGET_MS {
        over.push(format!("an input took {:.0} ms to paint (budget {PAINT_BUDGET_MS:.0} ms)", f.worst_ms));
    }
    if let Some(ms) = f.drag_ms.filter(|ms| *ms > PAINT_BUDGET_MS) {
        over.push(format!("a move of a drag took {ms:.0} ms to paint (budget {PAINT_BUDGET_MS:.0} ms)"));
    }
    if f.shift > SHIFT_BUDGET {
        over.push(format!("the layout shifted by {:.2} (budget {SHIFT_BUDGET:.2})", f.shift));
    }
    if over.is_empty() {
        Ok(())
    } else {
        Err(over.join("; "))
    }
}

#[cfg(test)]
#[path = "judge_tests.rs"]
mod tests;
