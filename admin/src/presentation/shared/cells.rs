//! The cells and texts that formats share: the text of a value the way a person reads it, the title of a
//! related item, a number with its unit, and the plain cell that every format falls back on for a value
//! it cannot show.

use super::values;
use crate::i18n::numbers::value_text;
use crate::presentation::Cell;
use crate::util::options::read;
use dioxus::prelude::*;
use serde_json::Value;

/// The options of the `number` format.
#[derive(Default)]
struct NumberOptions {
    decimals: Option<u64>,
    unit: String,
    /// `before` puts the unit before the number; the default is after it.
    position: String,
}

headla_wire::json_read!(NumberOptions {
    decimals,
    unit: default,
    position: default
});

/// The label of a related item.
pub fn related_label(c: &Cell) -> String {
    let rel = c.f.related.clone().unwrap_or_default();
    c.schema
        .collection(&rel)
        .map(|col| col.label_of_related(c.v))
        .unwrap_or_default()
}

/// The text of a value the way a person reads it: choices by their label, a related item by its title.
pub fn spoken(c: &Cell) -> String {
    match (c.f.kind.as_str(), c.v) {
        (_, Value::Null) => String::new(),
        ("m2o", Value::Object(_)) => related_label(c),
        ("o2m" | "m2m", Value::Array(_)) => super::many::titles(c).join(", "),
        // A number is spoken as the cell shows it (digits grouped, a decimal as it was typed), so a cell that fits has no tooltip.
        ("integer" | "float", Value::Number(_) | Value::String(_)) if !c.f.primary => {
            value_text(c.v, c.f.kind == "integer", None, c.env)
        }
        (_, Value::String(s)) if !c.f.choices.is_empty() => c.f.value_text(s),
        (_, Value::String(s)) => s.clone(),
        (_, Value::Array(a)) => a
            .iter()
            .map(|x| x.as_str().map_or_else(|| x.to_string(), String::from))
            .collect::<Vec<_>>()
            .join(", "),
        (_, other) => other.to_string(),
    }
}

/// "12.5 kg": a number with the unit and the places of the format.
pub fn number_cell(c: &Cell) -> String {
    let o: NumberOptions = read(&c.f.format_options);
    let places = o.decimals.map(|d| d as u32);
    let text = value_text(c.v, c.f.kind == "integer", places, c.env);
    with_unit(&text, &o)
}

/// All digits of a number, grouped: it is read from its text, never through a float.
pub fn exact_number(c: &Cell) -> String {
    value_text(c.v, false, None, c.env)
}

/// "12.345 kg": a number with the unit of the format and all its digits.
pub fn exact_number_cell(c: &Cell) -> String {
    with_unit(&exact_number(c), &read(&c.f.format_options))
}

fn with_unit(text: &str, o: &NumberOptions) -> String {
    values::with_unit(text, &o.unit, o.position != "before")
}

/// A list of words or numbers (tags) as `guide, schema`; nothing for any other value.
pub fn tag_words(v: &Value) -> Option<String> {
    let list = v
        .as_array()
        .filter(|l| !l.is_empty() && l.iter().all(|x| x.is_string() || x.is_number()))?;
    Some(
        list.iter()
            .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_string))
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// Do the words of `tag_words` tell every list from every other one: texts only, none of them empty, with a comma or with a space at an end?
pub fn words_are_exact(v: &Value) -> bool {
    let whole = |s: &str| !s.is_empty() && s.trim() == s && !s.contains(',');
    v.as_array()
        .is_some_and(|l| l.iter().all(|x| x.as_str().is_some_and(whole)))
}

/// The value as it is: numbers in the number font, JSON in the code font, the rest as text; the value of a colour field as its swatch
/// (issue #249).
pub fn plain_cell(c: &Cell) -> Element {
    if let Some(code) = super::colour_of_field(c.f, c.v) {
        return rsx! { super::ColourSwatch { code } };
    }
    match (c.f.kind.as_str(), c.v) {
        // A list of words (tags) reads as words, `guide, schema`, not as JSON (issue #995).
        ("json", other) if tag_words(other).is_some() => {
            let words = tag_words(other).unwrap_or_default();
            rsx! { span { "{words}" } }
        }
        ("json", other) => rsx! { span { class: "mono", "{other}" } },
        // A number is read with its digits grouped and a decimal as it was typed; an id stays as it is.
        ("integer" | "float", other @ (Value::Number(_) | Value::String(_))) if !c.f.primary => {
            let text = value_text(other, c.f.kind == "integer", None, c.env);
            rsx! { span { class: "num", "{text}" } }
        }
        ("integer" | "float", other) => rsx! { span { class: "num", "{other}" } },
        (_, Value::String(s)) => rsx! { span { "{s}" } },
        (_, other) => rsx! { span { "{other}" } },
    }
}

/// The cell of a timestamp (the two date formats, issue #532): what `text` writes for it in the number font, the stored text
/// when `text` cannot read it, and the plain cell for any other value.
pub fn date_cell(c: &Cell, text: impl Fn(&str) -> Option<String>) -> Element {
    match c.v {
        Value::String(s) => match date_words(s, text) {
            Some(t) => rsx! { span { class: "num", "{t}" } },
            None => rsx! { span { "{s}" } },
        },
        _ => plain_cell(c),
    }
}

/// What a date cell draws: the text of the format, set apart from the words around it in a language written from right to left (issue #1938).
fn date_words(stored: &str, text: impl Fn(&str) -> Option<String>) -> Option<String> {
    text(stored).map(|t| crate::i18n::isolate(&t))
}

/// The tooltip of a timestamp: its full date and time, the stored text when it is not one, and the spoken value of any other
/// value.
pub fn date_title(c: &Cell) -> String {
    match c.v {
        Value::String(s) => crate::i18n::dates::full(s).unwrap_or_else(|| s.clone()),
        _ => spoken(c),
    }
}

#[cfg(test)]
#[path = "cells_tests.rs"]
mod tests;
