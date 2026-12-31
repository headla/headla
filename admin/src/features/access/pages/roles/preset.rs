//! The "Fill in" block of the side panel (issue #1311): the fields the server fills in when a write leaves them out, each with its
//! value: one the person types in the field's own control, "the signed-in person" or "now". The block belongs to an allow on Add or
//! Edit of a collection. Rows become the `presets` of the grant and back. Pure logic, so it is unit-tested.

use super::person_fit::{fit_of, Fit, Related};
use super::scope::asks_save;
use crate::app::state::{CollectionInfo, FieldInfo, Schema};
use crate::i18n::{isolate, t};
use headla_core::access::resources;
use headla_core::items::decimal::Decimal;
use headla_core::items::variables::variable_of;
use headla_core::ANON_ROLE;
use serde_json::{json, Map, Value};

/// What a row fills in.
#[derive(Clone, PartialEq, Debug)]
pub enum Fill {
    /// A fixed value, as it is stored: a stored null is a value too (the server takes it for a field that is not required).
    Value(Value),
    /// The text typed in a JSON field, kept as typed: it may not be valid yet, and it is not rewritten while it is typed.
    Text(String),
    /// A new row that has no value yet: Done waits for it.
    Empty,
    /// The id of the person who writes.
    Person,
    /// The moment of the write.
    Now,
}

/// One row of the block: a field and what is put in it.
#[derive(Clone, PartialEq, Debug)]
pub struct Preset {
    pub field: String,
    pub fill: Fill,
}

impl Preset {
    pub fn new(field: &str, fill: Fill) -> Preset {
        Preset {
            field: field.into(),
            fill,
        }
    }

    /// What keeps the row from being saved.
    pub fn problem(&self) -> Option<Problem> {
        match &self.fill {
            Fill::Empty => Some(Problem::Missing),
            Fill::Text(t) => serde_json::from_str::<Value>(t)
                .err()
                .map(|e| Problem::Json(e.to_string())),
            _ => None,
        }
    }
}

/// Why a row can not be saved yet.
#[derive(Clone, PartialEq, Debug)]
pub enum Problem {
    /// No value is chosen.
    Missing,
    /// The typed text is not JSON; the reason the parser gives.
    Json(String),
}

impl Problem {
    /// What the panel says about the row of `field`.
    pub fn said(&self, field: &str) -> String {
        match self {
            Problem::Missing => t!("access-fill-in-unfinished"),
            Problem::Json(e) => t!(
                "access-roles-isn-t-valid-json",
                label = isolate(field),
                e = isolate(e)
            ),
        }
    }
}

impl Fill {
    /// The text the control of the field `f` shows for the row: a JSON field shows its stored value as JSON (a string with its quotes).
    pub fn shown_for(&self, f: &FieldInfo) -> String {
        match (&self, f.kind.as_str()) {
            (Fill::Value(v), "json") if !v.is_null() => v.to_string(),
            _ => self.shown(),
        }
    }

    /// The text a control shows for the row.
    pub fn shown(&self) -> String {
        match self {
            Fill::Value(v) => text_of(v),
            Fill::Text(t) => t.clone(),
            _ => String::new(),
        }
    }
}

/// How a row works: a field the role may not write is always filled with the value; one it may write, only when left empty.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Always,
    WhenEmpty,
}

/// Does the panel of this cell have the block (an add or an edit of a collection; a system area takes no presets)?
pub fn asks_fill_in(privilege: &str, collection: &str) -> bool {
    asks_save(privilege) && !resources::is_resource(collection)
}

/// Can a preset fill the field of `c`? Not the key, a field the server fills in (the order of a junction's links too), a result of a
/// formula, or a field read from other items: the ones the server's `unfillable` names.
fn fillable(c: &CollectionInfo, f: &FieldInfo) -> bool {
    !f.automatic()
        && !c.is_link_order(&f.field)
        && f.formula.is_none()
        && !f.holds_many()
        && !f.no_column()
}

/// The fields of `c` the block lists.
pub fn offered(c: &CollectionInfo) -> Vec<&FieldInfo> {
    c.fields.iter().filter(|f| fillable(c, f)).collect()
}

/// Does the field take the signed-in person (text, a UUID, a link to a person)? Not on the public role, which has none, and not in a
/// field with a list of choices, whose own check the id of a person fails.
pub fn takes_person(f: &FieldInfo, related: Related, role: &str) -> bool {
    role != ANON_ROLE
        && f.choices.is_empty()
        && fit_of(&f.field, std::slice::from_ref(f), related) == Some(Fit::Holds)
}

/// Does the field take the moment of the write?
pub fn takes_now(f: &FieldInfo) -> bool {
    f.kind == "dateTime"
}

/// A field the block can fill, with the variables it takes.
#[derive(Clone, PartialEq, Debug)]
pub struct FillField {
    pub info: FieldInfo,
    pub person: bool,
    pub now: bool,
}

/// The fields the block of a cell of `role` offers: none when the cell has no block.
pub fn fill_fields(
    schema: &Schema,
    role: &str,
    collection: &str,
    privilege: &str,
) -> Vec<FillField> {
    let Some(info) = schema
        .collection(collection)
        .filter(|_| asks_fill_in(privilege, collection))
    else {
        return vec![];
    };
    let related = |name: &str| {
        schema
            .collection(name)
            .map(|c| (c.id_type.clone(), c.fields.clone()))
    };
    offered(info)
        .into_iter()
        .map(|f| FillField {
            person: takes_person(f, &related, role),
            now: takes_now(f),
            info: f.clone(),
        })
        .collect()
}

/// How the row of `field` works for a role that may write `writable` (none: every field).
pub fn mode_of(field: &str, writable: &Option<Vec<String>>) -> Mode {
    match writable {
        Some(list) if !list.iter().any(|k| k == field) => Mode::Always,
        _ => Mode::WhenEmpty,
    }
}

/// The text a control shows for a stored value (a list or an object as JSON text).
pub fn text_of(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// The value of a scalar field that the text of its control stands for; null for no text. A decimal stays the text it was typed as
/// (`1234.50`), never through a float, as in the item form. What no type takes stays text: the server says so under the row.
pub fn value_of(f: &FieldInfo, text: &str) -> Value {
    let t = text.trim();
    if t.is_empty() {
        return Value::Null;
    }
    match f.kind.as_str() {
        "boolean" => Value::Bool(t == "true"),
        // A link holds the key of the item, of the kind of its collection's keys, as in the item form.
        "m2o" | "o2o" => f.link_key(t).map_or_else(|| json!(t), Value::from),
        "integer" => t.parse::<i64>().map_or_else(|_| json!(t), Value::from),
        "float" | "decimal" => json!(Decimal::parse(t).map_or_else(|| t.to_string(), |d| d.text())),
        _ => json!(text),
    }
}

/// The row's fill for the text of the control of `f`: none for no text, the text itself for JSON, else the value of its type.
pub fn fill_of(f: &FieldInfo, text: &str) -> Fill {
    match (text.trim().is_empty(), f.kind.as_str()) {
        (true, _) => Fill::Empty,
        (false, "json") => Fill::Text(text.to_string()),
        _ => Fill::Value(value_of(f, text)),
    }
}

/// The field a refusal of the server is about, when it names one of the rows by its key in quotes: the words are then said under that
/// row. The grant's columns are checked first, and a listed column that does not exist is refused as `Field "x" doesn't exist in "y"`:
/// that one is about the columns, not a preset. Every other refusal that names a row (a value it can not take) is about the preset.
pub fn refused<'a>(
    said: &str,
    rows: &'a [Preset],
    columns: &Option<Vec<String>>,
) -> Option<&'a str> {
    let about_column =
        |k: &str| said.contains("doesn't exist") && columns.iter().flatten().any(|c| c == k);
    rows.iter()
        .map(|r| r.field.as_str())
        .find(|k| !about_column(k) && said.contains(&format!("\"{k}\"")))
}

/// The keys of the rows whose field the block does not list (a field deleted or turned into a formula after the preset was saved):
/// they are still drawn, so the person can see and remove them.
pub fn unlisted<'a>(rows: &'a [Preset], fields: &[FillField]) -> Vec<&'a str> {
    rows.iter()
        .map(|r| r.field.as_str())
        .filter(|k| !fields.iter().any(|f| f.info.field == *k))
        .collect()
}

/// The field of the first row that can not be saved yet, and why.
pub fn open(rows: &[Preset]) -> Option<(&str, Problem)> {
    rows.iter()
        .find_map(|r| r.problem().map(|p| (r.field.as_str(), p)))
}

/// The field of the first row that can not be saved yet.
pub fn unfinished(rows: &[Preset]) -> Option<&str> {
    open(rows).map(|(field, _)| field)
}

/// The `presets` of a grant for the rows; none when there are none (the grant then clears them).
pub fn to_map(rows: &[Preset]) -> Option<Map<String, Value>> {
    let map: Map<String, Value> = rows
        .iter()
        .map(|r| {
            let v = match &r.fill {
                Fill::Value(v) => v.clone(),
                Fill::Text(t) => serde_json::from_str(t).unwrap_or_else(|_| json!(t)),
                Fill::Empty => Value::Null,
                Fill::Person => json!({"_fn": "auth.uid"}),
                Fill::Now => json!({"_fn": "now"}),
            };
            (r.field.clone(), v)
        })
        .collect();
    Some(map).filter(|m| !m.is_empty())
}

/// The rows a grant's presets stand for, in the order of the fields.
pub fn from_map(presets: Option<&Map<String, Value>>) -> Vec<Preset> {
    presets
        .into_iter()
        .flatten()
        .map(|(field, v)| {
            let fill = match variable_of(v).map(|variable| variable.id()) {
                Some("auth.uid") => Fill::Person,
                Some("now") => Fill::Now,
                _ => Fill::Value(v.clone()),
            };
            Preset::new(field, fill)
        })
        .collect()
}

#[cfg(test)]
#[path = "preset_tests.rs"]
mod tests;
