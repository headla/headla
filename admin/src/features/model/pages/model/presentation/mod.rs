//! The Control and Format pickers of the field editor, with an editor for the options of each and a
//! live preview (issue #1). The two pickers list what fits the data type of the field; the first
//! entry is "Default", the control or format the type gives, so a field works without any setup.
//! Which options a control or a format has comes from its entry in `headla_core::presentation` and the
//! editor of them is `crate::presentation::options`; the server checks every option again when the field
//! is saved and says which part is wrong.

mod preview;
pub mod sample;

use super::field_editor::{edit, FieldDraft};
use crate::app::state::Schema;
use crate::components::SelectField;
use crate::i18n::t;
use crate::presentation::options::{put, OptionsEditor};
use crate::presentation::shared::colour_of_field;
use dioxus::prelude::*;
use headla_core::presentation::{controls, formats, OptionSpec};
use preview::Preview;
use sample::{choices_of, default_control, default_format, field_type};

/// ("", "Default (Text)") and then every control that fits the type.
fn control_choices(kind: &str, has_choices: bool) -> Vec<(String, String)> {
    let default = controls::default_for(field_type(kind), has_choices);
    let mut out = vec![(
        String::new(),
        t!("model-model-default", label = default.meta().label),
    )];
    out.extend(
        controls::for_type(field_type(kind))
            .into_iter()
            .map(|c| (c.id().to_string(), c.meta().label.to_string())),
    );
    out
}

/// ("", "Default (Plain)") and then every format that fits the type.
fn format_choices(kind: &str, has_choices: bool) -> Vec<(String, String)> {
    let default = formats::default_for(field_type(kind), has_choices);
    let mut out = vec![(
        String::new(),
        t!("model-model-default", label = default.meta().label),
    )];
    out.extend(
        formats::for_type(field_type(kind))
            .into_iter()
            .map(|f| (f.id().to_string(), f.meta().label.to_string())),
    );
    out
}

/// The options of a control, as its entry describes them (none for an id that is not known).
fn control_options(id: &str) -> Vec<OptionSpec> {
    controls::shared()
        .get(id)
        .map(|c| c.options().to_vec())
        .unwrap_or_default()
}

/// The options of a format.
fn format_options(id: &str) -> Vec<OptionSpec> {
    formats::shared()
        .get(id)
        .map(|f| f.options().to_vec())
        .unwrap_or_default()
}

/// What the draft changes when the control or the format picks another one: its options start empty.
fn set_control(draft: Signal<Option<FieldDraft>>, name: String) {
    edit(draft, |d| {
        d.control = name;
        d.control_options = serde_json::Value::Null;
    });
}

fn set_format(draft: Signal<Option<FieldDraft>>, name: String) {
    edit(draft, |d| {
        d.format = name;
        d.format_options = serde_json::Value::Null;
    });
}

/// The pickers, their options and the preview; only the picker of the control and the preview for a field of which a project may change
/// no more (`control_only`).
#[component]
pub fn PresentationEditor(
    draft: Signal<Option<FieldDraft>>,
    schema: Schema,
    #[props(default)] control_only: bool,
) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    let has = !choices_of(&d.choices).is_empty();
    let control = if d.control.is_empty() {
        default_control(&d.kind, has).to_string()
    } else {
        d.control.clone()
    };
    let format = if d.format.is_empty() {
        default_format(&d.kind, has).to_string()
    } else {
        d.format.clone()
    };
    let choices = choices_of(&d.choices);
    let info = sample::draft_info(&d);
    let colour_values = colour_of_field(&info, &sample::sample_value(&info)).is_some();
    rsx! {
        div { class: "presentation", "data-testid": "presentation",
            div { class: "grid-2",
                div { class: if control_only { "span-2" },
                    SelectField {
                        label: t!("model-model-control"), value: d.control.clone(), options: control_choices(&d.kind, has), testid: "field-control",
                        description: t!("model-model-how-value-is-edited-in"), onchange: move |v| set_control(draft, v),
                    }
                    if !control_only {
                        OptionsEditor {
                            key: "control-{control}", specs: control_options(&control), options: d.control_options.clone(), choices: choices.clone(), testid: "control-option",
                            onchange: move |(k, v): (String, Option<serde_json::Value>)| edit(draft, |x| put(&mut x.control_options, &k, v)),
                        }
                    }
                }
                if !control_only {
                    div {
                        SelectField {
                            label: t!("common-format"), value: d.format.clone(), options: format_choices(&d.kind, has), testid: "field-format",
                            description: t!("model-model-how-value-is-shown-in"), onchange: move |v| set_format(draft, v),
                        }
                        OptionsEditor {
                            key: "format-{format}", specs: format_options(&format), options: d.format_options.clone(), choices, colour_values, testid: "format-option",
                            onchange: move |(k, v): (String, Option<serde_json::Value>)| edit(draft, |x| put(&mut x.format_options, &k, v)),
                        }
                    }
                }
            }
            Preview { draft: d, schema }
        }
    }
}
