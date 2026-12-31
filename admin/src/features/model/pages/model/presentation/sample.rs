//! The preview's data: the field of a draft as the admin knows fields (`FieldInfo`), a sample value
//! that fits it, and that value as the text the form keeps. Pure code, unit-tested.

use super::super::field_editor::FieldDraft;
use crate::app::state::{FieldInfo, Schema};
use crate::i18n::t;
use crate::presentation::controls;
use crate::util::options::read;
use headla_core::model::types;
use headla_core::presentation::{controls as core_controls, formats};
use headla_core::time::iso_of;
use headla_core::FieldType;
use serde_json::{json, Value};

/// The limits a number control is given.
#[derive(Default)]
struct Range {
    min: Option<f64>,
    max: Option<f64>,
}

headla_wire::json_read!(Range { min, max });

/// The words of the choices typed in the editor ("draft, published").
pub fn choices_of(text: &str) -> Vec<String> {
    text.split(',')
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .collect()
}

/// The type of the draft; a draft always has a known one.
pub fn field_type(kind: &str) -> FieldType {
    FieldType::from_api(kind).unwrap_or(types::string::TYPE)
}

/// The control the type gives (what a field without a chosen control has).
pub fn default_control(kind: &str, has_choices: bool) -> &'static str {
    core_controls::default_for(field_type(kind), has_choices).id()
}

/// Where the item form puts a field edited with this control (a control the registry does not know is a text: the writing column).
pub fn control_place(id: &str) -> headla_core::Place {
    core_controls::shared()
        .get(id)
        .map_or(headla_core::Place::Main, |c| c.place())
}

/// The place the draft's field has when none is chosen: the place of its control, the one the type gives when none is chosen.
pub fn draft_place(d: &FieldDraft) -> headla_core::Place {
    let has = !choices_of(&d.choices).is_empty();
    if d.control.is_empty() {
        control_place(default_control(&d.kind, has))
    } else {
        control_place(&d.control)
    }
}

/// The format the type gives.
pub fn default_format(kind: &str, has_choices: bool) -> &'static str {
    formats::default_for(field_type(kind), has_choices).id()
}

/// The draft as a field: the control and the format that are chosen, else the ones of the type.
pub fn draft_info(d: &FieldDraft) -> FieldInfo {
    let choices = choices_of(&d.choices);
    let has = !choices.is_empty();
    let pick = |chosen: &str, default: &str| {
        if chosen.is_empty() {
            default.to_string()
        } else {
            chosen.to_string()
        }
    };
    FieldInfo {
        field: if d.name.trim().is_empty() {
            "preview".into()
        } else {
            d.name.trim().to_string()
        },
        kind: d.kind.clone(),
        required: d.required,
        help_text: d.help_text.clone(),
        related: (d.kind == "m2o").then(|| d.related.clone()),
        control: pick(&d.control, default_control(&d.kind, has)),
        control_options: d.control_options.clone(),
        format: pick(&d.format, default_format(&d.kind, has)),
        format_options: d.format_options.clone(),
        choices,
        ..FieldInfo::default()
    }
}

/// A number in the middle of the range the control is given (a slider from 0 to 10 shows 5, not 1840).
fn in_range(f: &FieldInfo) -> Option<Value> {
    let range: Range = read(&f.control_options);
    let (min, max) = (range.min?, range.max?);
    let middle = (min + max) / 2.0;
    match f.kind.as_str() {
        "integer" => Some(json!(middle.round() as i64)),
        "float" => Some(json!(middle)),
        _ => None,
    }
}

/// A value of the draft's type to show: a choice, the sample of its control (a colour, tags), a number, a
/// date two days ago, a related item.
pub fn sample_value(f: &FieldInfo) -> Value {
    if f.kind == "string" && !f.choices.is_empty() {
        return json!(f.choices[0]);
    }
    if let Some(v) = in_range(f) {
        return v;
    }
    if let Some(v) = controls::view(&f.control).sample(f) {
        return v;
    }
    match f.kind.as_str() {
        "string" => json!(t!("model-model-sample-text")),
        "text" => json!(t!("model-model-sample-text-with-bold-word")),
        "integer" => json!(1840),
        "float" => json!(12.5),
        "boolean" => json!(true),
        "dateTime" => json!(iso_of(crate::i18n::env().now_secs() - 2 * 86_400)),
        "json" => json!({"sample": 1}),
        "m2o" => json!({"id": 1}),
        _ => json!(t!("model-model-sample")),
    }
}

/// The sample related item of a many-to-one with its title in the field the related collection is labelled by (its title field, else
/// its first text field), so the preview shows a title and not "#1" (issue #249); the sample as it is for any other field, and for a
/// collection whose items have no title.
pub fn with_related_title(schema: &Schema, f: &FieldInfo, v: Value) -> Value {
    let label = f
        .related
        .as_deref()
        .filter(|_| f.kind == "m2o")
        .and_then(|r| schema.collection(r))
        .and_then(|c| c.label_field());
    match (label, v) {
        (Some(field), Value::Object(mut item)) => {
            item.insert(field, json!(t!("common-sample-item-1")));
            Value::Object(item)
        }
        (_, other) => other,
    }
}

/// A value as the text the form keeps for it.
pub fn form_text(f: &FieldInfo, v: &Value) -> String {
    if let Some(text) = f.plain_text(v) {
        return text;
    }
    match v {
        Value::Object(o) if f.kind == "m2o" => {
            o.get("id").map(|i| i.to_string()).unwrap_or_default()
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft(kind: &str) -> FieldDraft {
        FieldDraft {
            name: "views".into(),
            kind: kind.into(),
            ..FieldDraft::default()
        }
    }

    #[test]
    fn the_draft_gets_the_control_and_the_format_of_its_type_unless_it_chose_others() {
        let d = draft("integer");
        let f = draft_info(&d);
        assert_eq!(
            (f.control.as_str(), f.format.as_str(), f.field.as_str()),
            ("number", "plain", "views")
        );
        let chosen = FieldDraft {
            control: "slider".into(),
            format: "number-with-unit".into(),
            ..d
        };
        let g = draft_info(&chosen);
        assert_eq!(
            (g.control.as_str(), g.format.as_str()),
            ("slider", "number-with-unit")
        );
        let list = FieldDraft {
            choices: "draft, live ,".into(),
            ..draft("string")
        };
        let l = draft_info(&list);
        assert_eq!(
            (l.control.as_str(), l.format.as_str(), l.choices.len()),
            ("dropdown", "badge", 2)
        );
        assert_eq!(draft_info(&FieldDraft::default()).field, "preview");
        assert_eq!(draft_info(&draft("m2o")).format, "related-item-title");
    }

    #[test]
    fn the_sample_related_item_has_a_title_in_the_label_field_of_its_collection() {
        use crate::app::state::CollectionInfo;
        let field = |name: &str, kind: &str| FieldInfo {
            field: name.into(),
            kind: kind.into(),
            ..FieldInfo::default()
        };
        let authors = CollectionInfo {
            name: "authors".into(),
            fields: vec![field("id", "integer"), field("name", "string")],
            ..CollectionInfo::default()
        };
        let counts = CollectionInfo {
            name: "counts".into(),
            fields: vec![field("id", "integer")],
            ..CollectionInfo::default()
        };
        let schema = Schema {
            collections: vec![authors, counts],
            ..Schema::default()
        };
        let to = |related: &str| FieldDraft {
            related: related.into(),
            ..draft("m2o")
        };
        let f = draft_info(&to("authors"));
        let v = with_related_title(&schema, &f, sample_value(&f));
        assert_eq!(v, json!({"id": 1, "name": t!("common-sample-item-1")}));
        let titled = schema.collection("authors").map(|c| c.label_of_related(&v));
        assert_eq!(titled, Some(t!("common-sample-item-1")), "not #1");
        let none = draft_info(&to("counts"));
        assert_eq!(
            with_related_title(&schema, &none, json!({"id": 1})),
            json!({"id": 1}),
            "no title to show"
        );
        let text = draft_info(&draft("string"));
        assert_eq!(with_related_title(&schema, &text, json!("a")), json!("a"));
    }

    #[test]
    fn a_number_with_a_range_is_shown_in_the_middle_of_it() {
        let slider = FieldDraft {
            control: "slider".into(),
            control_options: json!({"min": 0, "max": 10}),
            ..draft("integer")
        };
        assert_eq!(sample_value(&draft_info(&slider)), json!(5));
        let decimal = FieldDraft {
            control_options: json!({"min": 0.0, "max": 1.0}),
            ..draft("float")
        };
        assert_eq!(sample_value(&draft_info(&decimal)), json!(0.5));
        // Without a range the sample is as it was.
        assert_eq!(sample_value(&draft_info(&draft("integer"))), json!(1840));
    }

    #[test]
    fn every_kind_has_a_sample_that_its_control_can_hold() {
        for kind in [
            "string", "text", "integer", "float", "boolean", "dateTime", "json", "uuid", "m2o",
        ] {
            let f = draft_info(&draft(kind));
            let v = sample_value(&f);
            assert!(!v.is_null(), "{kind}");
            assert!(!form_text(&f, &v).is_empty(), "{kind}");
        }
        let tags = FieldDraft {
            control: "tags".into(),
            ..draft("json")
        };
        assert_eq!(sample_value(&draft_info(&tags)), json!(["first", "second"]));
        let live = FieldDraft {
            choices: "draft,live".into(),
            ..draft("string")
        };
        assert_eq!(sample_value(&draft_info(&live)), json!("draft"));
        let date = draft_info(&draft("dateTime"));
        assert_eq!(
            form_text(&date, &json!("2026-01-31T09:30:00+00:00")),
            "2026-01-31T09:30"
        );
        assert_eq!(
            form_text(&draft_info(&draft("m2o")), &json!({"id": 7})),
            "7"
        );
    }
}
