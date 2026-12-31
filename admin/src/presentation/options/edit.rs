//! How the text typed in an input becomes the value of an option, and how the options of a field are
//! changed (pure code, unit-tested). Which options a control or a format has, and which kind of input
//! each needs, is the `OptionSpec` list of its entry in `headla_core::presentation`; the server checks
//! every option again when the field is saved. Nothing here names a control or a format.

use crate::i18n::t;
use headla_core::presentation::OptionKind;
use serde_json::{json, Map, Value};

/// What typed text means for an option: a value, or None for "not set", or an error to show.
pub fn read(kind: OptionKind, text: &str) -> Result<Option<Value>, String> {
    let t = text.trim();
    Ok(match kind {
        OptionKind::Text | OptionKind::Pick(_) => {
            (!t.is_empty() || matches!(kind, OptionKind::Pick(_))).then(|| json!(t))
        }
        OptionKind::Int | OptionKind::Number if t.is_empty() => None,
        OptionKind::Int => Some(json!(t
            .parse::<u64>()
            .map_err(|_| t!("options-edit-whole-number-0-or-more"))?)),
        OptionKind::Number => {
            let n: f64 = t.parse().map_err(|_| t!("options-edit-number"))?;
            Some(
                serde_json::Number::from_f64(n)
                    .map(Value::Number)
                    .ok_or(t!("options-edit-number"))?,
            )
        }
        OptionKind::List => Some(json!(t
            .split(',')
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>())),
        OptionKind::Bool(_) | OptionKind::Colors => None,
    })
}

/// The text an option shows in its input.
pub fn text_of(kind: OptionKind, v: &Value) -> String {
    match (kind, v) {
        (_, Value::Null) => String::new(),
        (_, Value::String(s)) => s.clone(),
        (OptionKind::List, Value::Array(a)) => a
            .iter()
            .filter_map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        (_, other) => other.to_string(),
    }
}

/// The words shown for a choice of a pick option: a stored word in its words ("icon" as "Icon", issue #249), never the bare key; the
/// empty choice as "(none)"; a choice that is not a word (a prefix such as `https://`) as it is written.
pub fn pick_label(word: &str) -> String {
    if word.is_empty() {
        t!("presentation-options-none")
    } else if word.chars().all(|c| c.is_ascii_alphabetic()) {
        crate::i18n::codes::label(word)
    } else {
        word.to_string()
    }
}

/// Set (or take away) one option of an options object.
pub fn put(options: &mut Value, key: &str, value: Option<Value>) {
    if !options.is_object() {
        *options = Value::Object(Map::new());
    }
    if let Some(map) = options.as_object_mut() {
        match value {
            Some(v) => map.insert(key.to_string(), v),
            None => map.remove(key),
        };
    }
}

/// The colour map after one choice got a colour ("grey" takes the entry away: it is the default).
pub fn with_colour(colors: &Value, choice: &str, colour: &str) -> Value {
    let mut map = colors.as_object().cloned().unwrap_or_default();
    if colour == "grey" || colour.is_empty() {
        map.remove(choice);
    } else {
        map.insert(choice.to_string(), json!(colour));
    }
    Value::Object(map)
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
