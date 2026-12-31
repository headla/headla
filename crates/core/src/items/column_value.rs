//! What to write into one column: a checked value, or something PostgreSQL fills in.

use crate::model::Field;
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub enum ColumnValue {
    /// A value already checked with `coerce` (Null = SQL NULL). The writes of one batch share equal values (`ValuePool`).
    Value(Arc<Value>),
    /// `now()`
    Now,
    /// The person the write is recorded under: the signed-in person, else the person who made the API token (issue #742).
    CurrentUser,
    /// `gen_random_uuid()`
    NewUuid,
    /// An update: `now()` when the column is still empty and the field `field` is not yet `value` (the item becomes published now), else
    /// the column as it is (issue #317).
    NowWhenFirst { field: String, value: String },
}

/// The column values of a write, in field order.
pub type Row = Vec<(Field, ColumnValue)>;
