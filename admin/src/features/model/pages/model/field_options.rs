//! The options of a field in the list: the chips on a desktop, the text line on a phone and the quick look (issues #286, #341, #342, #458).

use crate::app::state::FieldInfo;
use crate::i18n::{codes, isolate_each, t};
use dioxus::prelude::*;

/// The option badges as text, each option starting with a capital: "Primary key, Required, …" (issue #458).
pub(super) fn options_text(f: &FieldInfo) -> String {
    let mut out: Vec<String> = vec![];
    for (on, t) in [
        (f.primary, t!("model-model-primary-key")),
        (f.required, t!("model-field-required")),
        (f.unique && !f.primary, t!("model-field-unique")),
        (f.indexed, t!("model-field-indexed")),
        (f.hidden, t!("model-field-hidden")),
    ] {
        if on {
            out.push(headla_core::title_case(&t));
        }
    }
    out.extend(
        f.kinds
            .iter()
            .filter(|s| *s != "m2o")
            .map(|s| headla_core::title_case(&codes::label(s))),
    );
    if let Some(w) = half_width(f) {
        out.push(w);
    }
    // The phone line says what the desktop's chips say, the number of choices too (issue #342).
    if !f.choices.is_empty() {
        out.push(choices_chip(f.choices.len()));
    }
    out.join(", ")
}

/// The width a person chose for the field in the item form, said only when it is half a row (full is what a field has anyway; issue #284).
fn half_width(f: &FieldInfo) -> Option<String> {
    (f.width == Some(headla_core::Width::Half)).then(|| t!("model-model-width-half"))
}

/// The choices of a field in words: "Choices: Published, Draft, Archived" (issue #341), the tooltip of its chip.
fn choices_text(f: &FieldInfo) -> String {
    let words: Vec<String> = f.choices.iter().map(|c| f.value_text(c)).collect();
    t!("model-model-choices", list = isolate_each(&words))
}

/// The chip of the choices: "3 choices", which fits the column where the whole list was cut off (issue #342).
fn choices_chip(count: usize) -> String {
    t!("model-model-choices-count", count = count)
}

/// The options of a field as chips; the ID field's last chip is the kind of ID it holds (`key_type`). Every chip of the cell has
/// one style: filled and grey, as the Type column's chips are filled (issue #546 review).
#[component]
pub(super) fn Options(f: FieldInfo, #[props(default)] key_type: String) -> Element {
    rsx! {
        div { class: "row", style: "gap:0.25rem;flex-wrap:wrap",
            // One chip style for every option (issue #341).
            if f.primary { span { class: "badge default", {headla_core::title_case(&t!("model-model-primary-key"))} } }
            if f.required { span { class: "badge default", {headla_core::title_case(&t!("model-field-required"))} } }
            if f.unique && !f.primary { span { class: "badge default", {headla_core::title_case(&t!("model-field-unique"))} } }
            if f.indexed { span { class: "badge default", "data-testid": "badge-indexed", {headla_core::title_case(&t!("model-field-indexed"))} } }
            if f.hidden { span { class: "badge default", {headla_core::title_case(&t!("model-field-hidden"))} } }
            for sp in f.kinds.iter().filter(|s| *s != "m2o") { span { key: "{sp}", class: "badge default", {codes::label(sp)} } }
            if let Some(w) = half_width(&f) { span { class: "badge default", "data-testid": "badge-width", "{w}" } }
            if !f.choices.is_empty() {
                span { class: "badge default", title: choices_text(&f), "aria-label": choices_text(&f), "data-testid": "badge-choices",
                    {choices_chip(f.choices.len())}
                }
            }
            if !key_type.is_empty() { span { class: "badge default", "data-testid": "badge-id-type", "{key_type}" } }
        }
    }
}

/// On a phone the type and the options are the second line; the ID field's says what kind of ID it holds instead of its type, which the
/// first line already names: "Item ID · Time-ordered code" (issue #286).
pub(super) fn phone_line(primary: bool, type_label: &str, options: &str, key_type: &str) -> String {
    if primary {
        return [options.to_string(), key_type.to_string()].join(" · ");
    }
    [type_label.to_string(), options.to_string()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The quick look of a field: its key, type, options, note and, for the ID field, the kind of ID.
pub(super) fn details(
    f: &FieldInfo,
    type_label: String,
    options: String,
    key_type: String,
) -> Vec<(String, String)> {
    let options = if options.is_empty() {
        "none".into()
    } else {
        options
    };
    [
        (t!("model-model-key"), f.field.clone()),
        (t!("model-model-type"), type_label),
        (t!("model-model-options"), options),
        (t!("common-note"), f.help_text.clone()),
    ]
    .into_iter()
    .chain(f.primary.then(|| (t!("model-model-id-type"), key_type)))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // No existing test covers the choices tooltip; this is the first (issue #438).
    #[test]
    fn the_choices_tooltip_shows_the_text_of_each_choice() {
        let f = FieldInfo {
            choices: vec!["in_progress".into(), "done_ok".into()],
            choice_texts: vec!["Still going".into(), String::new()],
            ..FieldInfo::default()
        };
        assert!(choices_text(&f).ends_with("Still going, Done ok"));
    }

    // The closest test is the one above (it builds a `FieldInfo` too); it checks a tooltip, this checks the line of options.
    #[test]
    fn a_half_width_field_says_so_in_its_options_and_a_full_one_does_not() {
        let half = FieldInfo {
            width: Some(headla_core::Width::Half),
            ..FieldInfo::default()
        };
        assert_eq!(options_text(&half), "Half row");
        let full = FieldInfo {
            width: Some(headla_core::Width::Full),
            ..FieldInfo::default()
        };
        assert_eq!(options_text(&full), "");
    }
}
