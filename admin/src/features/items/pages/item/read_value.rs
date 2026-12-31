//! A value Headla fills in or a field set to read-only (a view counter) is shown in a quiet box with a lock mark at its end, so it is not
//! taken for an input that can be typed in (issues #495, #995). The text is the one the tables show (the format of the field), so a date,
//! a badge or a number reads the same in both places.

use super::values::stored_value;
use crate::app::state::{AppState, FieldInfo, Schema};
use crate::components::icons;
use crate::i18n::t;
use crate::presentation::shared::{held, refused_note, Offered};
use crate::presentation::{controls, formats};
use dioxus::prelude::*;
use serde_json::Value;

/// The value the form shows for a read-only field: the form's current text for it (so a slug that follows another field, or an open draft,
/// shows what is in the form now), as the value of the field's type; nothing when the text is not one.
pub fn shown_value(f: &FieldInfo, text: &str) -> Value {
    match stored_value(f, text.to_string()).ok() {
        // The form holds a date and time as `2026-09-18T14:30`, typed in UTC: the instant it stands for, so it reads like every
        // other time, in the person's zone (issue #109).
        Some(Value::String(t)) if f.kind == "dateTime" && t.len() == 16 => {
            Value::String(format!("{t}:00Z"))
        }
        other => other.unwrap_or(Value::Null),
    }
}

/// Is this field shown as a value, not an input? One the project set to read-only is, and so is every field of a page the person may only
/// read, or one they may not change (`locked`): it is drawn in a quiet box with a lock mark, which no input has.
pub fn is_text(f: &FieldInfo, locked: bool) -> bool {
    f.readonly || locked
}

/// The field with no cut on its text: the table cell cuts a long text at `max_length`, a form shows the whole value. A date and time
/// with no format of its own, or one written as a distance ("3 months ago"), is written as the moment with its zone ("Sep 18, 2026 at
/// 14:30 UTC"), as the side panel writes one (review of issue #109).
pub fn whole(f: &FieldInfo) -> FieldInfo {
    let mut f = f.clone();
    let distance = !formats::view(&f.format).names_the_moment();
    if f.kind == "dateTime" && distance {
        // The options of a distance (how many days it counts) mean nothing to a date.
        f.format_options = Value::Object(Default::default());
    }
    if f.kind == "dateTime" && (distance || matches!(f.format.as_str(), "" | "plain")) {
        f.format = "formatted-date".into();
    }
    if let Some(options) = f.format_options.as_object_mut() {
        options.remove("max_length");
    }
    f
}

/// The value a read-only page draws for a link: the linked item's label, not its id.
pub fn for_reading(f: &FieldInfo, value: Value, options: &[(String, String)]) -> Value {
    // A key is a number or a UUID (issue #286).
    let key = match &value {
        Value::String(id) => id.clone(),
        Value::Number(n) => n.to_string(),
        _ => return value,
    };
    if !f.points_at_one() {
        return value;
    }
    options
        .iter()
        .find(|(id, _)| *id == key)
        .map_or(value, |(_, label)| Value::String(label.clone()))
}

/// The value that the form's `text` stands for, as a person reads it: the format of the field, or the control's own words (Markdown is drawn).
/// A link whose choices could not be read is said to hold something.
fn in_words(schema: &Schema, f: &FieldInfo, text: &str, options: &Offered) -> Element {
    if options.failure().is_some() {
        return rsx! { "{held(f, text)}" };
    }
    if let Some(drawn) = controls::view(&f.control).summary(text) {
        return drawn;
    }
    let value = for_reading(f, shown_value(f, text), options.pairs());
    formats::cell(schema, &whole(f), &value)
}

/// The label of the field and its value as text, with the help text under it. A link whose choices could not be read says that, and that it
/// holds something, not its key (issue #1698).
#[component]
pub fn ReadOnlyValue(
    f: FieldInfo,
    text: String,
    help: String,
    #[props(default)] options: Offered,
) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let value = for_reading(&f, shown_value(&f, &text), options.pairs());
    let shown = whole(&f);
    let refused = options.failure();
    let tip = match refused {
        Some(_) => String::new(),
        None => formats::title(&schema, &shown, &value),
    };
    let control = controls::view(&f.control);
    let drawn = in_words(&schema, &f, &text, &options);
    // The hint of how to write a value (Markdown) is for editing: nobody types in a read-only field.
    let show_help = !help.is_empty() && !control.help_is_for_writing();
    rsx! {
        div { class: if f.formula.is_some() { "field read-value calculated" } else { "field read-value" }, "data-testid": "field-{f.field}",
            span { class: "label read-label", "{f.title()}"
                // A calculated field says so in a word, in a box that looks filled in and locked.
                if f.formula.is_some() { span { class: "calc-chip", {t!("items-item-calculated-chip")} } }
            }
            // A control that draws its text (Markdown: heading, bold, italics) shows it drawn here, not as marks run together on one line.
            div { class: "read-value-text", "data-testid": "field-{f.field}-value",
                title: if tip.is_empty() { None } else { Some(tip) },
                // The words (or the drawn Markdown) take the room and may shrink, so a long code line scrolls in its own box.
                div { class: "read-value-body", {drawn} }
                span { class: "read-lock", role: "img", "aria-label": super::lock::read_only_reason(&f), title: super::lock::read_only_reason(&f), {icons::icon("lock", 14)} }
            }
            if show_help { div { class: "description", "{help}" } }
        }
        if let Some(why) = refused { {refused_note(&format!("field-{}", f.field), why)} }
    }
}

#[cfg(test)]
#[path = "read_value_tests.rs"]
mod tests;
