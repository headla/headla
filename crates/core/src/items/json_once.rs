//! The JSON a request sends, in a query parameter (`filter`, `aggregate`, issue #1582) or as its body (issue #1608), in which a key
//! stands once in each object (OWASP ASVS 5.0.0 V15.3.7): the usual reader keeps the last of two equal keys, so a program in front of Headla that keeps the first would check
//! another request than the one that counts. The rule for whole parameters is in `repeated.rs`.

use super::told;
use crate::error::{ApiError, ApiResult};
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};
use std::fmt;

/// The JSON `text` of the query parameter `name`; refused when it is no JSON or when one of its objects has a key twice.
pub(crate) fn json_param(name: &str, text: &str) -> ApiResult<Value> {
    let read = serde_json::from_str::<Option<Once>>(text);
    read.map(Value::from).map_err(|e| {
        // `Once` takes every kind of value, so the only error about the data, not the spelling, is its own: a second key.
        ApiError::invalid_query(if e.is_data() {
            format!("\"{name}\" has {e}.")
        } else {
            format!("\"{name}\" is not valid JSON: {e}")
        })
    })
}

/// The key by which `serde_json` marks a text that it reads as JSON in the place of the object around it.
const RAW_VALUE: &str = "$serde_json::private::RawValue";

/// The JSON `body` of a request; refused when it is no JSON, when one of its objects has a key twice, or when it has the key [`RAW_VALUE`]:
/// a reader of [`Value`] takes the text under it for a part of the body, and this check does not look into texts.
pub fn json_body(body: &[u8]) -> ApiResult<Value> {
    let read = serde_json::from_slice::<Option<Once>>(body);
    let value = read.map(Value::from).map_err(|e| {
        // As in `json_param`: an error about the data is a second key.
        ApiError::invalid_payload(if e.is_data() {
            format!("The body has {e}.")
        } else {
            format!("Body is not valid JSON: {e}")
        })
    })?;
    if has_raw_value(&value) {
        return Err(ApiError::invalid_payload(format!(
            "Body is not valid JSON: the key \"{RAW_VALUE}\" cannot be used."
        )));
    }
    Ok(value)
}

/// Whether an object in `value`, which is as deep as the JSON reader allows at most, has the key [`RAW_VALUE`].
fn has_raw_value(value: &Value) -> bool {
    match value {
        Value::Object(o) => o.contains_key(RAW_VALUE) || o.values().any(has_raw_value),
        Value::Array(list) => list.iter().any(has_raw_value),
        _ => false,
    }
}

/// A JSON value other than `null` that is read like [`Value`], but refuses a second equal key in an object. An `Option` of it reads
/// every value: `None` is `null`, and [`Value::from`] turns it back into one.
#[derive(Default)]
struct Once(Value);

impl From<Once> for Value {
    fn from(once: Once) -> Value {
        once.0
    }
}

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(OnceVisitor).map(Once)
    }
}

struct OnceVisitor;

impl<'de> Visitor<'de> for OnceVisitor {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_bool<E>(self, v: bool) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_i64<E>(self, v: i64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_u64<E>(self, v: u64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_f64<E>(self, v: f64) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_str<E>(self, v: &str) -> Result<Value, E> {
        Ok(v.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Value, A::Error> {
        let mut list = vec![];
        while let Some(value) = seq.next_element::<Option<Once>>()? {
            list.push(value.into());
        }
        Ok(Value::Array(list))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Value, A::Error> {
        let mut object = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            if object.contains_key(&key) {
                let twice = format!("the key \"{}\" more than once in one object", told(&key));
                return Err(A::Error::custom(twice));
            }
            let value = map.next_value::<Option<Once>>()?;
            object.insert(key, value.into());
        }
        Ok(Value::Object(object))
    }
}

#[cfg(test)]
#[path = "json_once_tests.rs"]
mod tests;
