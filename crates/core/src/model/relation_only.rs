//! The properties only a relation has (issue #519): the collection it points at and how it does so. A new relation (issue #620)
//! keeps the collection it points at, its key column and its default delete rule; a change never changes any of them. Every other
//! value, on a new field or a change, is refused with a 422 that names the property, instead of being dropped without a word.
//! `related_collection` is another name for `foreign_key_table`, so both are read and checked as that one property; a refusal
//! still names the property as the caller sent it (issue #735), and a value that is not text is a 400 that names it. `null` is
//! the same as leaving a property out, and a value equal to the one `GET /fields` shows is no change, so a
//! field read from `GET /fields` can be sent back as it is. The uuid that points at the users (issue #393) is not a relation; it keeps
//! `foreign_key_table: "users"` and takes no other such property.

use crate::error::{ApiError, ApiResult};
use crate::items::told;
use crate::model::Field;
use serde_json::Value;

/// The relation-only properties, as the fields API names them: in `schema`, or at the top of the body.
pub const RELATION_ONLY: [&str; 7] = [
    "foreign_key_table",
    "related_collection",
    "foreign_key_column",
    "on_delete",
    "related_field",
    "junction_collection",
    "junction_field",
];

/// The relation-only properties `body` (a field as the fields API takes it) sets to a value that is not `null`, with the values:
/// one entry for each place it is given (`schema`, the top of the body) and each name, so every one is checked.
/// Each keeps the name the caller sent, so a refusal names a property the caller sent (issue #735); the checks read
/// `related_collection` as `foreign_key_table`, the one property both names stand for.
pub fn given(body: &Value) -> Vec<(&'static str, Value)> {
    let schema = body.get("schema").unwrap_or(&Value::Null);
    RELATION_ONLY
        .into_iter()
        .flat_map(|key| {
            [schema, body]
                .into_iter()
                .filter_map(move |place| place.get(key).filter(|x| !x.is_null()).cloned())
                .map(move |v| (key, v))
        })
        .collect()
}

/// The collection a new field points at: the first `foreign_key_table` (under either name, in either place) of `given`.
pub fn target(given: &[(&'static str, Value)]) -> Option<String> {
    given
        .iter()
        .find(|(key, _)| one_name(key) == "foreign_key_table")
        .and_then(|(_, v)| v.as_str())
        .map(String::from)
}

/// The one name a property is checked under: `related_collection` is `foreign_key_table`.
fn one_name(key: &str) -> &str {
    match key {
        "related_collection" => "foreign_key_table",
        other => other,
    }
}

/// Refuses a property `given` twice (in `schema` and at the top of the body, or under its two names) with two different values:
/// a relation points one way. The refusal names the first of the two, as the caller sent it.
pub fn refuse_disagreeing(given: &[(&'static str, Value)]) -> ApiResult<()> {
    let first = given.iter().enumerate().find_map(|(i, (key, v))| {
        given[..i]
            .iter()
            .find(|(k, w)| one_name(k) == one_name(key) && w != v)
    });
    match first {
        Some((key, _)) => Err(ApiError::not_applicable(*key, twice(one_name(key)))),
        None => Ok(()),
    }
}

/// Refuses the first of `given` whose value is not text with a 400 that names it: every relation-only property is a name.
fn refuse_wrong_type(given: &[(&'static str, Value)]) -> ApiResult<()> {
    match given.iter().find(|(_, v)| !v.is_string()) {
        Some((key, _)) => Err(ApiError::field(
            *key,
            format!("\"{key}\" is a name, given as text."),
        )),
        None => Ok(()),
    }
}

/// The value `GET /fields` shows for the relation-only property `key` of `field`; None for no value.
pub fn shown(field: &Field, key: &str) -> Option<String> {
    let related = field.related_collection.clone();
    match key {
        "foreign_key_table" | "related_collection" => related,
        "foreign_key_column" => related.map(|_| "id".to_string()),
        "on_delete" => crate::model::relations::of(field)
            .map(|k| field.on_delete.unwrap_or(k.delete_rule()).sql().to_string()),
        "related_field" => field.related_field.clone(),
        "junction_collection" => field.junction_collection.clone(),
        "junction_field" => field.junction_field.clone(),
        _ => None,
    }
}

/// Why a property given twice is refused.
fn twice(key: &str) -> String {
    if key == "foreign_key_table" {
        "The collection the relation points at is given twice (as \"foreign_key_table\" or \"related_collection\") with two different values, and a relation points at one.".to_string()
    } else {
        format!("\"{key}\" is given twice with two different values, and a relation takes one.")
    }
}

/// Refuses the first of `given` that the changed `field` would not keep: a value that is not text (400), then a value other than
/// the one it shows (422), as the fields API never changes a relation-only property.
pub fn refuse_lost(given: &[(&'static str, Value)], field: &Field) -> ApiResult<()> {
    refuse_wrong_type(given)?;
    match first_lost(given, field) {
        Some(key) => Err(ApiError::not_applicable(key, why(key, field))),
        None => Ok(()),
    }
}

/// Refuses what the new `field`, built from `given`, would not keep: a value that is not text (400), a property given twice with
/// two values, then any value
/// other than the one the field shows (issue #620): a delete rule, junction or related field a new relation does not take yet.
pub fn refuse_on_new(given: &[(&'static str, Value)], field: &Field) -> ApiResult<()> {
    refuse_wrong_type(given)?;
    if field.field_type.is_relation() {
        refuse_disagreeing(given)?;
    }
    match first_lost(given, field) {
        Some(key) if field.field_type.is_relation() => {
            let name = told(&field.field);
            let why = format!("The relation \"{name}\" is made without this \"{key}\": leave it out, or send the value the relation gets.");
            Err(ApiError::not_applicable(key, why))
        }
        Some(key) => Err(ApiError::not_applicable(key, why(key, field))),
        None => Ok(()),
    }
}

/// The first relation-only property of `given` whose value `field` does not show.
fn first_lost(given: &[(&'static str, Value)], field: &Field) -> Option<&'static str> {
    given
        .iter()
        .find(|(key, v)| shown(field, key).map(Value::String).as_ref() != Some(v))
        .map(|(key, _)| *key)
}

/// Why `key` is refused for `field`: it is no relation, or a relation that a change of the field does not re-point.
fn why(key: &str, field: &Field) -> String {
    let (name, kind) = (told(&field.field), field.field_type.api_name());
    if field.field_type.is_relation() {
        format!("\"{key}\" is set when the relation \"{name}\" is made, and a change of the field cannot change it.")
    } else if crate::users::link::points_at_users(field) {
        format!("\"{name}\" points at the users and at nothing else, and \"{key}\" is only for a relation.")
    } else {
        format!("\"{key}\" is only for a relation, and \"{name}\" is a {kind} field that is not a relation.")
    }
}

#[cfg(test)]
#[path = "relation_only_tests.rs"]
mod tests;
