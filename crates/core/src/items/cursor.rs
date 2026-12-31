//! The cursor of keyset paging (issue #525): `after=start` asks for the first page of a list that pages by cursor, and
//! `after=<cursor>` for the page after the row the cursor was made from. A cursor holds the values the last row of a page
//! sorts by (one for each key of `sort`, then its `id`), written as JSON and then as hexadecimal digits, so it is safe in a
//! URL as it is. A client treats it as opaque; the server reads every value as a bound parameter of the field's type.
//!
//! Values too long for a cursor (a long text, issue #1010) are left out: the cursor then holds only the `id` of the row
//! (`{"id": 7}`), and the row's sort values are read again when the next page is asked for. So [`MAX_CURSOR`] is one limit for
//! both sides: no cursor the server writes is longer, and none it reads.

use super::Key;
use crate::error::{ApiError, ApiResult};
use serde::{Serialize, Serializer};
use serde_json::{json, Value};
use std::fmt;

/// The longest cursor written and read, in characters: a few sort values and a key fit many times over.
pub const MAX_CURSOR: usize = 4096;

/// Where a page that pages by cursor starts. Its text ([`fmt::Display`], and as JSON) is what an answer gives as `next`.
#[derive(Clone, Debug, PartialEq)]
pub enum Cursor {
    /// The first page.
    Start,
    /// After the row whose sort values (then its `id`) these are.
    From(Vec<Value>),
    /// After the row with this key, whose sort values are too long for a cursor.
    Row(Key),
}

fn refused() -> ApiError {
    ApiError::invalid_query("\"after\" is \"start\" or the \"next\" of an earlier answer.")
}

/// Text as hexadecimal digits, two for each byte.
fn hex(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02x}")).collect()
}

/// The cursor that names its row by the key alone.
fn by_key(id: Value) -> String {
    hex(&json!({ "id": id }).to_string())
}

impl Cursor {
    /// The cursor of a row: its sort values, then its `id`; only the `id` when they are longer than a cursor may be.
    pub fn encode(values: &[Value]) -> String {
        let text = Value::Array(values.to_vec()).to_string();
        match values.last() {
            Some(id) if text.len() > MAX_CURSOR / 2 => by_key(id.clone()),
            _ => hex(&text),
        }
    }

    /// `start`, or a cursor made by [`Cursor::encode`]; anything else is refused.
    pub fn parse(text: &str) -> ApiResult<Cursor> {
        let text = text.trim();
        if text == "start" {
            return Ok(Cursor::Start);
        }
        if text.is_empty() || text.len() > MAX_CURSOR || text.len() % 2 == 1 {
            return Err(refused());
        }
        let bytes = (0..text.len())
            .step_by(2)
            .map(|i| {
                text.get(i..i + 2)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
            })
            .collect::<Option<Vec<u8>>>()
            .ok_or_else(refused)?;
        match serde_json::from_slice(&bytes) {
            Ok(Value::Array(values)) if !values.is_empty() => Ok(Cursor::From(values)),
            Ok(Value::Object(row)) if row.len() == 1 => row
                .get("id")
                .and_then(Key::read_value)
                .map(Cursor::Row)
                .ok_or_else(refused),
            _ => Err(refused()),
        }
    }
}

impl fmt::Display for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cursor::Start => f.write_str("start"),
            Cursor::From(values) => f.write_str(&Cursor::encode(values)),
            Cursor::Row(id) => f.write_str(&by_key(id.to_value())),
        }
    }
}

impl Serialize for Cursor {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}
