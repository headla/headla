//! How a value looks in a table cell, and its full text for the tooltip: the format of the field
//! decides (`components/format`).

use crate::app::state::{FieldInfo, Schema};
use crate::presentation::formats as format;
use dioxus::prelude::*;
use serde_json::Value;

/// Full text of a cell, shown as a tooltip when it is cut short.
pub fn cell_title(schema: &Schema, f: &FieldInfo, v: &Value) -> String {
    format::title(schema, f, v)
}

/// How a value looks in a table cell.
pub fn cell(schema: &Schema, f: &FieldInfo, v: &Value) -> Element {
    format::cell(schema, f, v)
}
