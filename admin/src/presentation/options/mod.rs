//! The inputs for the options of a control or a format, built from the `OptionSpec`s of its entry in
//! `headla_core::presentation` (so no option is described twice): a text, a number, a switch, a pick
//! from a list, a list of words, or a colour for each choice. A number that is half typed ("-") keeps its
//! text while the input is used and only a complete number changes the options.

mod edit;

pub use edit::{pick_label, put, read, text_of, with_colour};

use crate::components::{SelectField, Switch, TextField};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::presentation::{OptionKind, OptionSpec};
use headla_core::PALETTE;
use serde_json::Value;

/// The change of one option: its key and its new value (None takes it away).
pub type Change = (String, Option<Value>);

/// One option with a text input.
#[component]
fn TextOption(
    spec: OptionSpec,
    value: Value,
    testid: String,
    onchange: EventHandler<Change>,
) -> Element {
    let mut raw = use_signal(|| text_of(spec.kind, &value));
    let mut error = use_signal(String::new);
    rsx! {
        TextField {
            label: spec.label, value: raw(), placeholder: spec.hint, note: spec.note, testid: "{testid}-{spec.key}", error: error(),
            oninput: move |t: String| {
                raw.set(t.clone());
                match read(spec.kind, &t) {
                    Ok(v) => {
                        error.set(String::new());
                        onchange.call((spec.key.to_string(), v));
                    }
                    Err(e) => error.set(e),
                }
            },
        }
    }
}

/// A colour of the palette for each choice of the field.
#[component]
fn ColorsOption(
    spec: OptionSpec,
    value: Value,
    choices: Vec<String>,
    colour_values: bool,
    testid: String,
    onchange: EventHandler<Change>,
) -> Element {
    // A field whose values are colours shows each colour itself: nothing to choose, so a line of help sits right under the
    // format's select (issue #249).
    if choices.is_empty() && colour_values {
        return rsx! { div { class: "description option-note", "data-testid": "{testid}-{spec.key}-note", {t!("options-options-shows-own-colour")} } };
    }
    if choices.is_empty() {
        return rsx! { div { class: "description", {t!("options-options-add-choices-to-field-first", label = spec.label)} } };
    }
    let palette: Vec<(String, String)> = PALETTE
        .iter()
        .map(|c| (c.to_string(), headla_core::title_case(c)))
        .collect();
    rsx! {
        div { class: "field", role: "group", "aria-label": "{spec.label}",
            div { class: "label", "{spec.label}" }
            for choice in choices {
                SelectField {
                    key: "{choice}", label: choice.clone(), value: value[choice.as_str()].as_str().unwrap_or("grey").to_string(),
                    options: palette.clone(), testid: "{testid}-{spec.key}-{choice}",
                    onchange: {
                        let (value, choice) = (value.clone(), choice.clone());
                        move |c: String| onchange.call((spec.key.to_string(), Some(with_colour(&value, &choice, &c))))
                    },
                }
            }
        }
    }
}

/// The inputs of the options in `specs`.
#[component]
pub fn OptionsEditor(
    specs: Vec<OptionSpec>,
    options: Value,
    choices: Vec<String>,
    /// The values of the field are colours (a colour field), so a colour for each value is not asked for.
    #[props(default)]
    colour_values: bool,
    testid: String,
    onchange: EventHandler<Change>,
) -> Element {
    rsx! {
        for spec in specs {
            match spec.kind {
                OptionKind::Bool(on) => rsx! {
                    // On the row of the inputs beside it, under the space of a label (issue #249).
                    div { key: "{spec.key}", class: "field switch-option",
                        Switch {
                            label: spec.label, checked: options[spec.key].as_bool().unwrap_or(on), testid: "{testid}-{spec.key}",
                            onchange: move |b: bool| onchange.call((spec.key.to_string(), Some(Value::Bool(b)))),
                        }
                        if !spec.note.is_empty() { div { class: "description field-note", "{spec.note}" } }
                    }
                },
                OptionKind::Pick(list) => rsx! {
                    SelectField {
                        key: "{spec.key}", label: spec.label, value: options[spec.key].as_str().unwrap_or(list[0]).to_string(),
                        options: list.iter().map(|w| (w.to_string(), pick_label(w))).collect::<Vec<_>>(),
                        testid: "{testid}-{spec.key}", note: spec.note,
                        onchange: move |w: String| onchange.call((spec.key.to_string(), Some(Value::String(w)))),
                    }
                },
                OptionKind::Colors => rsx! {
                    ColorsOption { key: "{spec.key}", spec, value: options[spec.key].clone(), choices: choices.clone(), colour_values, testid: testid.clone(), onchange }
                },
                _ => rsx! { TextOption { key: "{spec.key}", spec, value: options[spec.key].clone(), testid: testid.clone(), onchange } },
            }
        }
    }
}
