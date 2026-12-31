//! The item a person makes inside another item's form (the "Create" of a linked item): the values typed into the form of the
//! related collection as the JSON object the API reads as a nested item to make. Pure and tested.

use crate::app::state::{FieldInfo, RELATIONS};
use crate::i18n::{isolate, t};
use crate::presentation::controls;
use headla_core::items::decimal::Decimal;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// The fields of a collection a person fills in when making an item inside another form: the ones the server does not fill
/// in, that are not hidden or read-only, and that are not relations (those are linked from their own form).
pub fn fillable(fields: &[FieldInfo]) -> Vec<&FieldInfo> {
    fields
        .iter()
        .filter(|f| !f.automatic() && !f.hidden && !f.readonly)
        .filter(|f| !RELATIONS.contains(&f.kind.as_str()))
        .collect()
}

/// One typed value as JSON; None when nothing was typed (the field is left out and takes its default).
fn value_of(f: &FieldInfo, text: &str) -> Result<Option<Value>, String> {
    let label = isolate(&f.title());
    if f.kind == "boolean" {
        return Ok(Some(Value::Bool(text == "true")));
    }
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if let Some(wrong) = controls::view(&f.control).problem(f, text) {
        return Err(wrong);
    }
    Ok(Some(match f.kind.as_str() {
        "integer" => Value::from(
            t.parse::<i64>()
                .map_err(|_| t!("items-item-has-to-be-whole-number", label = label))?,
        ),
        "float" => Value::String(
            Decimal::parse(t)
                .ok_or_else(|| t!("items-item-has-to-be-number", label = label))?
                .text(),
        ),
        "json" => serde_json::from_str(t).map_err(|e| {
            t!(
                "access-roles-isn-t-valid-json",
                label = label,
                e = isolate(&e.to_string())
            )
        })?,
        _ => Value::String(text.to_string()),
    }))
}

/// The object to send for the values in `form`, or what is missing or wrong (the first problem).
pub fn draft_json(fields: &[FieldInfo], form: &HashMap<String, String>) -> Result<Value, String> {
    let mut out = Map::new();
    for f in fillable(fields) {
        let text = form.get(&f.field).map_or("", String::as_str);
        match value_of(f, text)? {
            Some(v) => {
                out.insert(f.field.clone(), v);
            }
            None if f.required && f.default_value.is_null() => {
                return Err(t!("shared-draft-is-required", title = isolate(&f.title())));
            }
            None => {}
        }
    }
    Ok(Value::Object(out))
}

/// What to call a draft item in the list: its first text value, else "New item".
pub fn draft_label(draft: &Value) -> String {
    draft
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
        .find_map(|v| v.as_str().filter(|s| !s.trim().is_empty()))
        .map_or_else(|| t!("common-new-item").to_string(), str::to_string)
}

/// The text of a form from (field, text) pairs, for the tests of the item form here and in its page (issue #532).
#[cfg(test)]
pub(crate) fn form(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field(name: &str, kind: &str) -> FieldInfo {
        FieldInfo {
            field: name.into(),
            kind: kind.into(),
            ..FieldInfo::default()
        }
    }

    #[test]
    fn typed_values_become_the_json_of_their_type_and_empty_ones_are_left_out() {
        let fields = vec![
            field("bio", "string"),
            field("age", "integer"),
            field("score", "float"),
            field("meta", "json"),
            field("public", "boolean"),
            field("note", "text"),
        ];
        let typed = form(&[
            ("bio", " hi "),
            ("age", "41"),
            ("score", "2.5"),
            ("meta", "{\"a\":1}"),
            ("public", "true"),
        ]);
        assert_eq!(
            draft_json(&fields, &typed),
            Ok(json!({"bio": " hi ", "age": 41, "score": "2.5", "meta": {"a": 1}, "public": true}))
        );
        assert_eq!(
            draft_json(&fields, &form(&[])),
            Ok(json!({"public": false}))
        );
    }

    #[test]
    fn a_wrong_value_or_a_missing_required_one_says_which_field() {
        let mut title = field("title", "string");
        title.required = true;
        let fields = vec![title, field("age", "integer")];
        assert_eq!(
            draft_json(&fields, &form(&[])),
            Err("Title is required.".into())
        );
        assert_eq!(
            draft_json(&fields, &form(&[("title", "x"), ("age", "old")])),
            Err("Age has to be a whole number.".into())
        );
        let mut with_default = field("title", "string");
        with_default.required = true;
        with_default.default_value = json!("untitled");
        assert!(
            draft_json(&[with_default], &form(&[])).is_ok(),
            "a default fills it in"
        );
    }

    #[test]
    fn only_what_a_person_fills_in_is_asked_for() {
        let mut hidden = field("secret", "string");
        hidden.hidden = true;
        let mut auto = field("created", "dateTime");
        auto.kinds = vec!["date-created".into()];
        let mut pk = field("id", "integer");
        pk.primary = true;
        let fields = vec![
            pk,
            auto,
            hidden,
            field("owner", "o2o"),
            field("bio", "string"),
        ];
        let names: Vec<&str> = fillable(&fields).iter().map(|f| f.field.as_str()).collect();
        assert_eq!(names, ["bio"]);
    }

    #[test]
    fn a_draft_is_called_by_its_first_text_or_new_item() {
        assert_eq!(
            draft_label(&json!({"n": 3, "bio": "Ada's bio"})),
            "Ada's bio"
        );
        assert_eq!(draft_label(&json!({"n": 3})), "New item");
        assert_eq!(draft_label(&json!(null)), "New item");
    }
}
