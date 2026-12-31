//! The "Default value" of the field editor (issue #249): a yes-or-no field picks Yes, No or no default; a short text or a number
//! is typed with the field's own control (a colour with the colour control, a choice from its choices, a number with its
//! steps); any other kind is a text box, read by `actions::parse_default` when the field is saved.

use super::field_editor::FieldDraft;
use super::presentation::sample::draft_info;
use crate::app::state::FieldInfo;
use crate::components::{SelectField, TextField};
use crate::i18n::t;
use crate::presentation::controls::FieldControl;
use dioxus::prelude::*;
use serde_json::{Map, Value};

/// How the default of a kind of field is typed.
#[derive(Debug, PartialEq, Eq)]
pub enum DefaultInput {
    /// Yes, No, or none.
    YesNo,
    /// The field's own control.
    Control,
    /// A plain text box.
    Text,
}

/// The input for the default of a field of this data type.
pub fn input_for(kind: &str) -> DefaultInput {
    match kind {
        "boolean" => DefaultInput::YesNo,
        "string" | "integer" | "float" => DefaultInput::Control,
        _ => DefaultInput::Text,
    }
}

/// The choices of a yes-or-no default: none first (the select shows its words while empty), then Yes and No.
pub fn yes_no_choices() -> Vec<(String, String)> {
    vec![
        (String::new(), t!("model-model-no-default")),
        ("true".into(), t!("common-yes")),
        ("false".into(), t!("common-no")),
    ]
}

/// The draft as the field its default is typed in: the control and options of the field, a label of its own and an id
/// that is not the preview's. An empty text box says that there is no default.
pub fn default_field(d: &FieldDraft) -> FieldInfo {
    let mut info = draft_info(d);
    if matches!(info.control.as_str(), "text" | "long-text") {
        info.control_options = with_hint(info.control_options);
    }
    FieldInfo {
        field: "default-value".into(),
        label: t!("model-model-default-value"),
        required: false,
        help_text: String::new(),
        ..info
    }
}

/// The options of a text control with "No default" as the words of its empty box.
fn with_hint(options: Value) -> Value {
    let mut options = match options {
        Value::Object(o) => o,
        _ => Map::new(),
    };
    options.insert("placeholder".into(), t!("model-model-no-default").into());
    Value::Object(options)
}

/// Change the default of the draft.
fn set(mut draft: Signal<Option<FieldDraft>>, v: String) {
    if let Some(x) = draft.write().as_mut() {
        x.default = v;
    }
}

/// The input of the default value.
#[component]
pub fn DefaultValue(draft: Signal<Option<FieldDraft>>) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    match input_for(&d.kind) {
        DefaultInput::YesNo => rsx! {
            SelectField { label: t!("model-model-default-value"), value: d.default.clone(), options: yes_no_choices(), testid: "field-default", onchange: move |v| set(draft, v) }
        },
        DefaultInput::Control => rsx! {
            FieldControl { f: default_field(&d), value: d.default.clone(), disabled: false, onchange: move |v| set(draft, v) }
        },
        DefaultInput::Text => rsx! {
            TextField { label: t!("model-model-default-value"), placeholder: t!("model-model-default-value-hint"), value: d.default.clone(), testid: "field-default", oninput: move |v| set(draft, v) }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::super::field_bodies::parse_default;
    use super::*;
    use serde_json::json;

    // The closest test is `actions_tests` (how a typed default is read); it has no draft or input, so the choice of input is here.
    #[test]
    fn a_yes_or_no_field_picks_its_default_and_the_choice_is_saved_as_a_boolean() {
        assert_eq!(input_for("boolean"), DefaultInput::YesNo);
        let choices = yes_no_choices();
        assert_eq!(choices[0].0, "", "no default comes first");
        assert_eq!(
            choices.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(),
            ["", "true", "false"]
        );
        assert_eq!(parse_default("true", "boolean", None), Ok(json!(true)));
        assert_eq!(parse_default("false", "boolean", None), Ok(json!(false)));
        assert_eq!(
            parse_default("", "boolean", None),
            Ok(serde_json::Value::Null)
        );
    }

    #[test]
    fn a_colour_or_a_number_is_typed_with_the_field_s_own_control() {
        let colour = FieldDraft {
            name: "tint".into(),
            kind: "string".into(),
            control: "color".into(),
            ..FieldDraft::default()
        };
        assert_eq!(input_for(&colour.kind), DefaultInput::Control);
        let f = default_field(&colour);
        assert_eq!(
            (f.control.as_str(), f.field.as_str()),
            ("color", "default-value")
        );
        assert_eq!(f.title(), t!("model-model-default-value"));
        // An empty text box says that there is no default; words the field shows in its own form are not about the default.
        let mut text = FieldDraft {
            control: String::new(),
            ..colour
        };
        let hint = |d: &FieldDraft| default_field(d).control_options["placeholder"].clone();
        assert_eq!(hint(&text), json!(t!("model-model-no-default")));
        text.control_options = json!({"placeholder": "Your name", "max_length": 9});
        assert_eq!(hint(&text), json!(t!("model-model-no-default")));
        assert_eq!(default_field(&text).control_options["max_length"], json!(9));
        assert_eq!(input_for("float"), DefaultInput::Control);
        assert_eq!(input_for("json"), DefaultInput::Text);
        assert_eq!(input_for("dateTime"), DefaultInput::Text);
    }
}
