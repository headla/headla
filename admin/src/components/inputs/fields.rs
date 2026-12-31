//! Form fields: text input, text area and select, each with label and description.

use super::{Opt, PasswordInput, Select, Textarea};
use crate::components::{icons, use_announce_error};
use crate::i18n::t;
use dioxus::prelude::*;

/// (value, Title Case label) pairs for a select.
pub fn title_case_options(values: &[&str]) -> Vec<(String, String)> {
    values
        .iter()
        .map(|v| (v.to_string(), crate::i18n::codes::label(v)))
        .collect()
}

/// The id that ties a label to its control: the test id, else the label in lower case with dashes.
fn control_id(testid: &str, label: &str) -> String {
    let base = if testid.is_empty() { label } else { testid };
    let slug: String = base
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("field-{slug}")
}

/// The id of the words a box points to: what is wrong with it, else why it is closed; empty when it has neither.
fn described_by(id: &str, error: &str, locked: bool) -> String {
    match (error.is_empty(), locked) {
        (false, _) => format!("{id}-error"),
        (true, true) => format!("{id}-reason"),
        (true, false) => String::new(),
    }
}

/// The box with its unit beside it, when it has one.
fn with_unit(input_box: Element, suffix: &str) -> Element {
    if suffix.is_empty() {
        return input_box;
    }
    rsx! { div { class: "input-with-unit", {input_box} span { class: "input-unit", "{suffix}" } } }
}

/// The box with a lock on it, when it is closed to the signed-in person.
fn behind_lock(control: Element, locked: bool) -> Element {
    if !locked {
        return control;
    }
    rsx! { div { class: "locked-box", {control} span { class: "box-lock", {icons::icon("lock", 16)} } } }
}

#[component]
pub fn TextField(
    label: String,
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] required: bool,
    #[props(default)] description: String,
    #[props(default = "text".to_string())] kind: String,
    #[props(default)] placeholder: String,
    #[props(default)] testid: String,
    #[props(default)] disabled: bool,
    #[props(default)] error: String,
    /// The most characters the field takes.
    #[props(default)]
    max_length: Option<u32>,
    /// A unit after the box ("hours"): the box is short, as a number is, and the unit stands beside it.
    #[props(default)]
    suffix: String,
    /// The box was left (a slug takes the hyphen that ends it off here).
    #[props(default)]
    onblur: EventHandler<()>,
    /// A sentence of help under the box.
    #[props(default)]
    note: String,
    /// Why the box is closed to the signed-in person, under it: the box has a lock and points to the words (`aria-describedby`); none when empty.
    #[props(default)]
    reason: String,
) -> Element {
    let id = control_id(&testid, &label);
    let locked = !reason.is_empty();
    let described = described_by(&id, &error, locked);
    use_announce_error(error.clone());
    let invalid = !error.is_empty();
    let control = if kind == "password" {
        rsx! { PasswordInput { id: id.clone(), value, testid: "{testid}", placeholder: "{placeholder}", autocomplete: "off", disabled, invalid, error_id: described, onchange: oninput } }
    } else {
        let input_box = rsx! {
            input {
                id: "{id}", class: if invalid { "input invalid" } else { "input" }, r#type: "{kind}", value: "{value}",
                "aria-invalid": invalid.then_some("true"),
                "aria-describedby": (!described.is_empty()).then(|| described.clone()),
                placeholder: "{placeholder}", disabled, maxlength: max_length.map(|n| n.to_string()),
                "data-testid": "{testid}", oninput: move |e| oninput.call(e.value()), onblur: move |_| onblur.call(()),
            }
        };
        with_unit(input_box, &suffix)
    };
    rsx! {
        div { class: "field",
            if !label.is_empty() {
                label { class: "label", r#for: "{id}",
                    "{label}"
                    if required { span { class: "req", "*" } }
                }
            }
            {behind_lock(control, locked)}
            // The help stands under the box, for a box that is typed in and for one that is only read (issue #1074).
            if !description.is_empty() { div { class: "description", "{description}" } }
            if locked { div { class: "locked-reason", id: "{id}-reason", "{reason}" } }
            if !note.is_empty() { div { class: "description field-note", "{note}" } }
            if !error.is_empty() {
                div { class: "error-text", id: "{id}-error", "data-testid": if testid.is_empty() { String::new() } else { format!("{testid}-error") }, "{error}" }
            }
        }
    }
}

/// A multi-line field with a label; it grows with its text.
#[component]
pub fn TextArea(
    label: String,
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] required: bool,
    #[props(default)] description: String,
    #[props(default)] mono: bool,
    #[props(default)] testid: String,
    #[props(default)] disabled: bool,
    #[props(default)] placeholder: String,
    #[props(default = 3)] rows: u32,
    /// A sentence of help under the box (what is missing, when it is required and empty).
    #[props(default)]
    note: String,
) -> Element {
    let id = control_id(&testid, &label);
    rsx! {
        div { class: "field",
            label { class: "label", r#for: "{id}",
                "{label}"
                if required { span { class: "req", "*" } }
            }
            Textarea { id: id.clone(), value, oninput, mono, testid: "{testid}", disabled, readonly: disabled, placeholder, rows }
            if !description.is_empty() { div { class: "description", "{description}" } }
            if !note.is_empty() { div { class: "description field-note", "{note}" } }
        }
    }
}

/// What an empty select shows: the words of its empty option ("Default (Switch)", issue #249), "Choose" when it cannot be
/// emptied.
pub fn placeholder_of(options: &[(String, String)], clearable: bool) -> String {
    match options.iter().find(|(v, _)| v.is_empty()) {
        Some((_, words)) if clearable => words.clone(),
        _ if clearable => t!("common-none-option"),
        _ => t!("common-choose"),
    }
}

/// May the select be emptied (a clear button, its empty option drawn as the hint)? Only an optional one with an empty option that
/// is not a default of its own (`default_option`).
pub fn can_clear(options: &[(String, String)], required: bool, default_option: bool) -> bool {
    !required && !default_option && options.iter().any(|(v, _)| v.is_empty())
}

/// A select with (value, label) options.
#[component]
pub fn SelectField(
    label: String,
    value: String,
    options: Vec<(String, String)>,
    onchange: EventHandler<String>,
    #[props(default)] required: bool,
    #[props(default)] description: String,
    #[props(default)] testid: String,
    #[props(default)] disabled: bool,
    /// Drawn before the label (the icon of the related collection).
    #[props(default = VNode::empty())]
    lead: Element,
    /// A sentence of help under the select.
    #[props(default)]
    note: String,
    /// The note says what is missing (drawn in the colour of a missing value).
    #[props(default)]
    note_missing: bool,
    /// What is wrong with the value: the box is marked and the sentence stands under it.
    #[props(default)]
    error: String,
    /// The empty option is a default of its own ("Any language (whole words)"): listed and shown like any other choice, and
    /// the select has no clear button.
    #[props(default)]
    default_option: bool,
) -> Element {
    let id = control_id(&testid, &label);
    let invalid = !error.is_empty();
    use_announce_error(error.clone());
    let clearable = can_clear(&options, required, default_option);
    let placeholder = placeholder_of(&options, clearable);
    let options: Vec<Opt> = options
        .iter()
        .filter(|(v, _)| !(clearable && v.is_empty()))
        .map(|(v, l)| Opt::new(v, l))
        .collect();
    rsx! {
        div { class: "field",
            if !label.is_empty() {
                label { class: "label label-lead", r#for: "{id}",
                    {lead}
                    "{label}"
                    if required { span { class: "req", "*" } }
                }
            }
            Select { id, value, options, onchange, testid: "{testid}", clearable, disabled, placeholder, invalid }
            if !description.is_empty() { div { class: "description", "{description}" } }
            if !note.is_empty() { div { class: if note_missing { "description field-note is-missing" } else { "description field-note" }, "{note}" } }
            if invalid { div { class: "error-text", "data-testid": "{testid}-error", "{error}" } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // New: no test reads a source file for its markup; the closest, `an_empty_select_shows_the_words_of_its_empty_option`
    // below, runs on values and cannot see a rendered attribute. It reads whole element blocks, so a line break cannot hide one.
    #[test]
    fn the_field_error_has_no_live_region_of_its_own() {
        use crate::util::source_blocks::with_own_live_region;
        let files = [
            ("fields.rs", include_str!("fields.rs"), "error-text"),
            (
                "reauth.rs",
                include_str!("../../features/auth/components/reauth.rs"),
                "auth-error",
            ),
            (
                "manage.rs",
                include_str!("../../features/users/pages/account/two_factor/manage.rs"),
                "error-text",
            ),
        ];
        for (name, source, marker) in files {
            let bad = with_own_live_region(source, marker);
            assert!(
                bad.is_empty(),
                "{name}: the shared announcer says errors: {bad:?}"
            );
        }
    }

    // Closest test: `the_field_error_has_no_live_region_of_its_own` above, which reads the source and works no id out.
    #[test]
    fn a_box_points_to_its_error_before_the_reason_it_is_closed() {
        assert_eq!(described_by("a", "Wrong.", true), "a-error");
        assert_eq!(described_by("a", "Wrong.", false), "a-error");
        assert_eq!(described_by("a", "", true), "a-reason");
        assert_eq!(described_by("a", "", false), "");
    }

    // The closest tests are those of `select` (the list and its keys); they are given a placeholder and never work one out.
    #[test]
    fn an_empty_select_shows_the_words_of_its_empty_option() {
        let opt = |v: &str, l: &str| (v.to_string(), l.to_string());
        let pickers = [opt("", "Default (Switch)"), opt("toggle", "Switch")];
        assert_eq!(
            placeholder_of(&pickers, true),
            "Default (Switch)",
            "not \"None\""
        );
        assert_eq!(placeholder_of(&pickers, false), t!("common-choose"));
        assert_eq!(placeholder_of(&[opt("a", "A")], false), t!("common-choose"));
        // Only an optional select with an empty option can be emptied; one whose empty option is a default of its own
        // (review of #293: "Any language (whole words)") lists it like the others and has no clear button.
        assert!(can_clear(&pickers, false, false));
        assert!(!can_clear(&pickers, true, false), "a required select");
        assert!(
            !can_clear(&pickers, false, true),
            "an empty option that is a default"
        );
        assert!(
            !can_clear(&[opt("a", "A")], false, false),
            "no empty option"
        );
    }
}
