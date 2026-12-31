//! The bodies the field editor sends (issue #820): a new field ([`FieldBody`]: its key, its type and what it holds) or a change
//! of one ([`FieldChange`]: none of these), both built from the same draft, so the two cannot set a member differently.

use super::field_editor::FieldDraft;
use crate::i18n::{isolate, t};
use headla_core::items::decimal::Decimal;
use headla_core::model::own_options::OwnSetting;
use headla_wire::model_field::{
    ChoiceValues, FieldBody, FieldChange, FieldMetaBody, FieldMetaChange, FieldSchemaBody,
    FieldSchemaChange,
};
use serde_json::{json, Value};

/// The default value typed in the editor, as JSON of the field's type. `link` is the kind of key of the collection a link points at,
/// when the admin knows it: a link's default is then a key of that kind only (issue #977).
pub fn parse_default(
    text: &str,
    kind: &str,
    link: Option<headla_core::model::id_types::KeyKind>,
) -> Result<Value, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(Value::Null);
    }
    Ok(match kind {
        "integer" => json!(t
            .parse::<i64>()
            .map_err(|_| t!("model-model-default-has-to-be-whole"))?),
        // A link's default is the key of an item: a number, a UUID or a text key (issues #286, #509, #977).
        "m2o" => crate::app::state::link_key(link, t)
            .map(Value::from)
            .ok_or_else(|| t!("model-model-default-has-to-be-key"))?,
        "float" => json!(Decimal::parse(t)
            .ok_or_else(|| t!("model-model-default-has-to-be-number"))?
            .text()),
        "boolean" => json!(matches!(t, "true" | "1" | "yes")),
        "json" => serde_json::from_str(t).map_err(|e| {
            t!(
                "model-model-default-isn-t-valid-json",
                e = isolate(&e.to_string())
            )
        })?,
        _ => json!(t),
    })
}

/// A chosen control or format; none chosen is null (the one the type gives).
fn name_or_null(name: &str) -> Option<String> {
    (!name.is_empty()).then(|| name.to_string())
}

/// Options as JSON: an object, `{}` when there are none.
fn options_of(v: &Value) -> Value {
    if v.is_object() {
        v.clone()
    } else {
        json!({})
    }
}

/// What the editor sets of a field's `meta`, for a new field and a change alike.
fn field_meta(d: &FieldDraft) -> FieldMetaChange {
    let choices: Vec<String> = d
        .choices
        .split(',')
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .collect();
    FieldMetaChange {
        required: Some(d.required),
        hidden: Some(d.hidden),
        searchable: d.searchable,
        // Only a searched field of a type found by its words may have it on (issues #293, #1008); any other draft sends it off.
        full_text: Some(super::full_text_switch::is_on(d)),
        readonly: Some(d.readonly),
        help_text: Some(d.help_text.clone()),
        label: Some(d.label.clone()),
        // null when nobody chose: the field follows its control, and a place stored earlier is cleared.
        place: Some(d.place.map(|p| p.api_name().to_string())),
        // null when nothing was chosen, so a layout stored earlier is cleared; a fold needs a heading (issue #284).
        width: Some(d.width.map(|w| w.api_name().to_string())),
        section: Some(Some(d.section.trim().to_string()).filter(|s| !s.is_empty())),
        collapsible: Some(d.collapsible && !d.section.trim().is_empty()),
        options: Some(ChoiceValues { choices }),
        control: Some(name_or_null(&d.control)),
        control_options: Some(options_of(&d.control_options)),
        format: Some(name_or_null(&d.format)),
        format_options: Some(options_of(&d.format_options)),
        formula: Some(Some(d.formula.trim().to_string()).filter(|f| !f.is_empty())),
        rules: Some(d.rules.iter().map(rule_shape).collect()),
    }
}

/// Does the draft make a new many-to-one field?
fn new_link(d: &FieldDraft) -> bool {
    d.editing.is_none() && d.kind == "m2o"
}

/// What the editor sets of a field's `schema`; only a new link names the collection it points at.
fn field_schema(d: &FieldDraft, default: Value) -> FieldSchemaBody {
    FieldSchemaBody {
        default_value: default,
        is_unique: d.unique,
        is_indexed: d.index && !d.unique,
        foreign_key_table: new_link(d).then(|| d.related.clone()),
    }
}

/// The body for a new field: a link is an integer that holds `m2o`.
pub fn field_body(d: &FieldDraft, default: Value) -> FieldBody {
    let relation = new_link(d);
    FieldBody {
        field: d.name.trim().to_string(),
        field_type: Some(if relation { "integer" } else { d.kind.as_str() }.to_string()),
        meta: FieldMetaBody {
            set: field_meta(d),
            kind: relation.then(|| vec!["m2o".to_string()]),
        },
        schema: Some(field_schema(d, default)),
    }
}

/// The body for a change of an existing field of `collection`: neither its key nor its type nor what it holds. A field every file has
/// sends only what a project may change of it (issue #1522).
pub fn field_change(collection: &str, d: &FieldDraft, default: Value) -> FieldChange {
    if d.stays_in(collection) {
        return FieldChange {
            meta: own_meta(field_meta(d)),
            schema: None,
        };
    }
    FieldChange {
        meta: field_meta(d),
        schema: Some(schema_change(field_schema(d, default))),
    }
}

/// Of `all` what a project may change of a field every file has.
fn own_meta(all: FieldMetaChange) -> FieldMetaChange {
    let mut own = FieldMetaChange::default();
    for setting in OwnSetting::ALL {
        match setting {
            OwnSetting::Label => own.label = all.label.clone(),
            OwnSetting::Control => {
                own.control = all.control.clone();
                own.control_options = all.control_options.clone();
            }
            OwnSetting::Place => own.place = all.place.clone(),
            OwnSetting::Width => own.width = all.width.clone(),
            OwnSetting::HelpText => own.help_text = all.help_text.clone(),
        }
    }
    own
}

/// The same `schema` as a change names it: every member, since the editor sets them all.
fn schema_change(s: FieldSchemaBody) -> FieldSchemaChange {
    FieldSchemaChange {
        default_value: Some(Some(s.default_value).filter(|v| !v.is_null())),
        is_unique: Some(s.is_unique),
        is_indexed: Some(s.is_indexed),
        foreign_key_table: s.foreign_key_table,
    }
}

/// A rule of the draft as the body of a change carries it.
fn rule_shape(r: &headla_core::items::rules::Rule) -> headla_wire::model_rules::RuleShape {
    headla_wire::model_rules::RuleShape {
        action: r.action.clone(),
        when: r.when.clone(),
        value: r.value.clone().filter(|v| !v.trim().is_empty()),
        message: r.message.clone().filter(|m| !m.trim().is_empty()),
    }
}
