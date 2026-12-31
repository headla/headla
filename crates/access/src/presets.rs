//! Presets (issue #1172): an allow grant for create or update can name fields and the value each gets when a request leaves it out.
//! [`checked_write`] is the one way a write of an item reaches the column check, so no write path can skip the presets: it checks the
//! fields the request sent, then fills in the others. The caller needs no right to a field that a preset fills. The row that comes out
//! is judged by the check rules of PostgreSQL like any other, so a preset carries no row past a rule or a deny.
//!
//! A preset only fills a plain column that a person could write: never the key, a field Headla fills in or works out, a field with no
//! column, or an item to make or change through a relation. One that names anything else is passed over.

use crate::columns::check_write_columns;
use crate::enforcer::Access;
use headla_core::items::variables::{now::offset_of, variable_of};
use headla_core::model::recipes::m2m;
use headla_core::model::types::{self, FilterClass};
use headla_core::time::iso_of;
use headla_core::*;
use serde_json::{Map, Value};

/// Why no preset can fill `f` of `c`, whatever its value, said after the name of the field; None when one can. A write passes such a field over,
/// and a grant that names one is refused (`rules/presets.rs`).
pub(crate) fn unfillable(c: &Collection, f: &Field) -> Option<&'static str> {
    if f.is_pk() {
        Some("is the key of the item")
    } else if f.is_auto() || m2m::is_link_order(c, f) {
        Some("is filled in by Headla")
    } else if f.is_calculated() {
        Some("is worked out by a formula")
    } else if !f.has_column() {
        Some("has no column of its own")
    } else {
        None
    }
}

/// Can a preset give `f` of `c` this value? See the top of this file.
fn fillable(c: &Collection, f: &Field, value: &Value) -> bool {
    let nested = f.field_type.is_relation() && value.is_object() && variable_of(value).is_none();
    unfillable(c, f).is_none() && !nested
}

/// The presets of the allow grants the caller holds on `c` for `privilege`, as they are stored: for one field the grant with the
/// lowest id wins. An administrator holds no grants, so no preset applies to them.
pub fn presets_for(
    snap: &Snapshot,
    c: &Collection,
    caller: &Caller,
    privilege: &str,
) -> Map<String, Value> {
    if caller.superuser {
        return Map::new();
    }
    let of_this_write = |g: &&Grant| {
        g.allows()
            && g.collection == c.collection
            && g.privilege == privilege
            && caller.holds_grants_of(&g.role_id, privilege)
    };
    let mut held: Vec<&Grant> = snap.grants.iter().filter(of_this_write).collect();
    held.sort_by_key(|g| g.id);
    let mut presets = Map::new();
    for (field, value) in held.iter().filter_map(|g| g.presets.as_ref()).flatten() {
        let fits = c.field(field).is_some_and(|f| fillable(c, f, value));
        if fits && !presets.contains_key(field) {
            presets.insert(field.clone(), value.clone());
        }
    }
    presets
}

/// A field a preset filled, and for a variable the column value the database works out when the row is written.
#[derive(Debug, Clone)]
struct Preset {
    field: String,
    variable: Option<ColumnValue>,
}

/// The fields of a write: those the request sent and those presets filled in.
#[derive(Debug, Clone)]
pub struct Filled {
    /// Every field with its value. A variable has the value it stands for now, so the rules and the value checks can read it.
    pub values: Map<String, Value>,
    presets: Vec<Preset>,
}

impl Filled {
    fn preset(&self, field: &str) -> Option<&Preset> {
        self.presets.iter().find(|p| p.field == field)
    }

    /// The values to keep for a write that happens later (a draft, a scheduled change): without the variables, because who writes
    /// and when is known only then.
    pub fn kept(&self) -> Map<String, Value> {
        let later = |field: &str| self.preset(field).is_some_and(|p| p.variable.is_some());
        let kept = self.values.iter().filter(|(field, _)| !later(field));
        kept.map(|(k, v)| (k.clone(), v.clone())).collect()
    }

    /// The names of the fields of [`Self::kept`] that presets filled in.
    pub fn kept_presets(&self) -> Vec<String> {
        let fixed = self.presets.iter().filter(|p| p.variable.is_none());
        fixed.map(|p| p.field.clone()).collect()
    }

    /// `row`, worked out from [`Self::values`], with the columns of the variables given by the database: the person the write is
    /// recorded under and the time of its transaction. A column that a rule gave another value keeps it, and so does one whose type
    /// does not take the variable as it is (the value is then the one worked out here).
    pub fn columns(&self, mut row: Row) -> Row {
        for (f, value) in &mut row {
            let variable = self.preset(&f.field).and_then(|p| p.variable.as_ref());
            let Some(variable) = variable.filter(|v| takes(f, v)) else {
                continue;
            };
            if matches!(value, ColumnValue::Value(v) if self.values.get(&f.field) == Some(&**v)) {
                *value = variable.clone();
            }
        }
        row
    }
}

/// Does a column of `f` take `variable` as the database gives it?
fn takes(f: &Field, variable: &ColumnValue) -> bool {
    match variable {
        ColumnValue::Now => f.field_type.filter_class() == FilterClass::Date,
        _ => [types::string::TYPE, types::text::TYPE].contains(&f.field_type),
    }
}

/// The column value of the variable that `preset` is; None for a fixed value and for a variable that presets do not take. A `now`
/// moved by an offset is none: only the time of the write itself can be filled in.
pub(crate) fn variable_column(preset: &Value) -> Option<ColumnValue> {
    match variable_of(preset)?.id() {
        "auth.uid" => Some(ColumnValue::CurrentUser),
        "now" if offset_of(preset).is_none() => Some(ColumnValue::Now),
        _ => None,
    }
}

/// What a preset fills in at `now` (seconds since 1970): its value, and the column value when it is a variable.
fn worked_out(preset: Value, caller: &Caller, now: i64) -> (Value, Option<ColumnValue>) {
    let variable = variable_column(&preset);
    let value = match variable {
        Some(ColumnValue::Now) => iso_of(now).into(),
        Some(_) => caller.recorded_person().into(),
        None => preset,
    };
    (value, variable)
}

/// The write `sent` of an item of `c` by `caller`, who needs `privilege`: refused when it names a field that does not exist, or one the
/// caller's column grants do not cover (403 when the caller may read it, else as one that does not exist, issue #1377); else with the
/// caller's presets for the fields it leaves out. `now` is the time in seconds since 1970.
pub fn checked_write(
    access: &Access,
    c: &Collection,
    caller: &Caller,
    privilege: &str,
    sent: &Map<String, Value>,
    now: i64,
) -> ApiResult<Filled> {
    check_write_columns(access, c, caller, privilege, sent)?;
    let mut filled = Filled {
        values: sent.clone(),
        presets: vec![],
    };
    for (field, preset) in presets_for(access, c, caller, privilege) {
        if sent.contains_key(&field) {
            continue;
        }
        let (value, variable) = worked_out(preset, caller, now);
        filled.values.insert(field.clone(), value);
        filled.presets.push(Preset { field, variable });
    }
    Ok(filled)
}

/// What is sent when the values `saved` earlier (a draft, a scheduled change) are written now: all but the fields named by `presets`, which
/// presets filled in then and nobody sent. [`checked_write`] fills in the presets of the person who writes now, as they are now, and
/// refuses a field that was sent and that this person may not write.
pub fn sent_again(saved: &Map<String, Value>, presets: &[String]) -> Map<String, Value> {
    let sent = saved.iter().filter(|(field, _)| !presets.contains(field));
    sent.map(|(k, v)| (k.clone(), v.clone())).collect()
}

#[cfg(test)]
#[path = "presets_tests.rs"]
mod tests;
