//! What is wrong with the fields of the item form, said at the field by its label (issue #256): the checks that need no request (a required value
//! that is not there, a number that is not one, JSON that does not parse) and the reasons the server gives for each field of a refused save
//! (`REQUIRED`, `DUPLICATE_VALUE`, `INVALID_VALUE`). A failure that belongs to no field of the form stays a banner.

use super::values::{stored_value, value_of};
use crate::api::Refused;
use crate::app::state::{CollectionInfo, FieldInfo};
use crate::i18n::{isolate, t};
use std::collections::HashMap;

/// The message of each field that is wrong, by the key of the field.
pub type Problems = HashMap<String, String>;

/// The words for a field: its label, and the reason. Only for a value that is not valid in some other way is the sentence of the server shown.
pub fn words(f: &FieldInfo, reason: &str, message: &str) -> String {
    match reason {
        "REQUIRED" => t!("items-item-field-is-required", label = isolate(&f.title())),
        "DUPLICATE_VALUE" => t!(
            "items-item-field-is-already-used",
            label = isolate(&f.title().to_lowercase())
        ),
        _ => message.to_string(),
    }
}

/// What is wrong with the form before it is sent: a required value that is empty, a value that is not of the kind of its field, and one
/// the control does not take. The control judges only what the person put in (`touched`), not what the item already held.
pub fn before_sending(
    info: &CollectionInfo,
    form: &HashMap<String, String>,
    touched: impl Fn(&str) -> bool,
) -> Problems {
    let mut out = Problems::new();
    for f in info
        .fields
        .iter()
        .filter(|f| !f.automatic() && !f.no_column())
    {
        let text = form.get(&f.field).cloned().unwrap_or_default();
        let read = if touched(&f.field) {
            value_of
        } else {
            stored_value
        };
        if f.required && f.kind != "boolean" && text.trim().is_empty() {
            out.insert(f.field.clone(), words(f, "REQUIRED", ""));
        } else if let Err(message) = read(f, text) {
            out.insert(f.field.clone(), message);
        }
    }
    if let Some(problem) = key_problem(info, form) {
        out.insert("id".into(), problem);
    }
    out
}

/// What is wrong with the key typed for a new item of a collection whose keys the person gives (issue #509): none, or not one of the
/// collection's kind. None when the form has no key (a saved item keeps its key; Headla makes the keys of other collections).
fn key_problem(info: &CollectionInfo, form: &HashMap<String, String>) -> Option<String> {
    let text = form.get("id").filter(|_| super::rows::key_given(info))?;
    let label = t!("items-item-key-label");
    let kind = headla_core::model::id_types::of(&info.id_type).key_kind();
    if text.trim().is_empty() {
        Some(t!("items-item-field-is-required", label = isolate(&label)))
    } else if kind.parse(text).is_none() {
        Some(t!("items-item-key-invalid", label = label))
    } else {
        None
    }
}

/// What a refused save says: the problems of the fields of the form, and the message that is left for the banner (None when every
/// problem is at a field).
pub fn from_refused(info: &CollectionInfo, r: &Refused) -> (Problems, Option<String>) {
    let mut out = Problems::new();
    let mut elsewhere = false;
    for p in &r.fields {
        match info.fields.iter().find(|f| f.field == p.field) {
            Some(f) => {
                out.insert(f.field.clone(), words(f, &p.reason, &p.message));
            }
            None => elsewhere = true,
        }
    }
    let banner = (out.is_empty() || elsewhere).then(|| r.message.clone());
    (out, banner)
}

/// The first field of the form (in the order of the form) that has a problem.
pub fn first(info: &CollectionInfo, problems: &Problems) -> Option<String> {
    info.fields
        .iter()
        .find(|f| problems.contains_key(&f.field))
        .map(|f| f.field.clone())
}

#[cfg(test)]
#[path = "problems_tests.rs"]
mod tests;
