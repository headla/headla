//! Reading a shape from JSON with little code. The admin runs in the browser, where every byte of code is downloaded, and the code
//! `#[derive(Deserialize)]` writes for a struct is large (a visitor for a map, another for a list, one for the field names).
//! The answers of the API are read by the code of this module instead: `json_read!` lists the fields of a shape and the shape is
//! read by a few calls to shared functions, so a new shape costs a few bytes for each field and not a visitor.
//!
//! The shapes still implement `serde::Deserialize` (through `FromJson`), so a server, a test or a client reads them as before. What
//! a field reads as is the same as what the derive read: a missing field is an error unless it is an `Option` (none) or marked
//! `default`; `null` is none for an `Option` and an error for anything else.

use serde::de::Error as _;
use serde_json::{Map, Value};
use std::fmt;

/// Why a value is not the shape: what is wrong and, for a field, which one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError(String);

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl ReadError {
    fn new(text: impl Into<String>) -> ReadError {
        ReadError(text.into())
    }

    /// The same error, said of the field `name`.
    fn of(self, name: &str) -> ReadError {
        ReadError(format!("{name}: {}", self.0))
    }
}

/// A shape that is read from a JSON value.
pub trait FromJson: Sized {
    fn from_json(v: &Value) -> Result<Self, ReadError>;
}

/// What a field of a shape is read from: the value at its key, which is absent when the key is.
pub trait Field: Sized {
    fn read(at: Option<&Value>) -> Result<Self, ReadError>;
}

fn present(at: Option<&Value>) -> Result<&Value, ReadError> {
    at.ok_or_else(|| ReadError::new("the field is missing"))
}

fn wrong(expected: &str, got: &Value) -> ReadError {
    let kind = match got {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    };
    ReadError::new(format!("expected {expected}, found {kind}"))
}

impl Field for String {
    fn read(at: Option<&Value>) -> Result<String, ReadError> {
        match present(at)? {
            Value::String(s) => Ok(s.clone()),
            other => Err(wrong("text", other)),
        }
    }
}

impl Field for bool {
    fn read(at: Option<&Value>) -> Result<bool, ReadError> {
        match present(at)? {
            Value::Bool(b) => Ok(*b),
            other => Err(wrong("a boolean", other)),
        }
    }
}

impl Field for f64 {
    fn read(at: Option<&Value>) -> Result<f64, ReadError> {
        let v = present(at)?;
        v.as_f64().ok_or_else(|| wrong("a number", v))
    }
}

impl Field for Value {
    fn read(at: Option<&Value>) -> Result<Value, ReadError> {
        present(at).cloned()
    }
}

impl Field for Map<String, Value> {
    fn read(at: Option<&Value>) -> Result<Map<String, Value>, ReadError> {
        match present(at)? {
            Value::Object(o) => Ok(o.clone()),
            other => Err(wrong("an object", other)),
        }
    }
}

/// A whole number: read as a 64-bit one and narrowed to the type, which says when it does not fit.
fn whole<T: TryFrom<i64>>(at: Option<&Value>) -> Result<T, ReadError> {
    let v = present(at)?;
    let n = v.as_i64().ok_or_else(|| wrong("a whole number", v))?;
    T::try_from(n).map_err(|_| ReadError::new("the number is out of range"))
}

macro_rules! whole_fields {
    ($($t:ty),+) => {$(
        impl Field for $t {
            fn read(at: Option<&Value>) -> Result<$t, ReadError> {
                whole(at)
            }
        }
    )+};
}

whole_fields!(i64, u32, u16);

impl Field for u64 {
    fn read(at: Option<&Value>) -> Result<u64, ReadError> {
        let v = present(at)?;
        v.as_u64().ok_or_else(|| wrong("a whole number", v))
    }
}

impl<T: Field> Field for Option<T> {
    fn read(at: Option<&Value>) -> Result<Option<T>, ReadError> {
        match at {
            None | Some(Value::Null) => Ok(None),
            some => T::read(some).map(Some),
        }
    }
}

impl<T: Field> Field for Vec<T> {
    fn read(at: Option<&Value>) -> Result<Vec<T>, ReadError> {
        match present(at)? {
            Value::Array(items) => items
                .iter()
                .enumerate()
                .map(|(i, item)| T::read(Some(item)).map_err(|e| e.of(&i.to_string())))
                .collect(),
            other => Err(wrong("a list", other)),
        }
    }
}

/// The object a shape is read from, and the keys read from it so far.
#[derive(Debug)]
pub struct Reader<'a> {
    value: &'a Value,
    object: &'a Map<String, Value>,
    seen: Vec<&'static str>,
}

impl<'a> Reader<'a> {
    pub fn of(value: &'a Value) -> Result<Reader<'a>, ReadError> {
        match value {
            Value::Object(object) => Ok(Reader {
                value,
                object,
                seen: Vec::new(),
            }),
            other => Err(wrong("an object", other)),
        }
    }

    /// A field that has to be there (an `Option` may be left out).
    pub fn get<T: Field>(&mut self, name: &'static str) -> Result<T, ReadError> {
        self.seen.push(name);
        T::read(self.object.get(name)).map_err(|e| e.of(name))
    }

    /// A field that is its default when it is left out.
    pub fn or_default<T: Field + Default>(&mut self, name: &'static str) -> Result<T, ReadError> {
        self.seen.push(name);
        match self.object.get(name) {
            None => Ok(T::default()),
            some => T::read(some).map_err(|e| e.of(name)),
        }
    }

    /// A field whose `null` is not the same as being left out: left out is `None`, `null` is `Some(None)`.
    pub fn nullable<T: Field>(
        &mut self,
        name: &'static str,
    ) -> Result<Option<Option<T>>, ReadError> {
        self.seen.push(name);
        match self.object.get(name) {
            None => Ok(None),
            some => Option::<T>::read(some).map(Some).map_err(|e| e.of(name)),
        }
    }

    /// A shape whose fields are in the same object as the fields of this one.
    pub fn flatten<T: FromJson>(&self) -> Result<T, ReadError> {
        T::from_json(self.value)
    }

    /// The fields no one read: what a shape that keeps the fields it does not know holds.
    pub fn rest(&self) -> Map<String, Value> {
        self.object
            .iter()
            .filter(|(key, _)| !self.seen.contains(&key.as_str()))
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect()
    }
}

/// Make a shape readable: `json_read!(User { id, email, first_name: default })` reads `User` field by field.
///
/// A field is `name` (read as it is), `name: default` (its default when left out), `name: "key"` (read from another key),
/// `name: nullable` (an `Option<Option<T>>`: left out and `null` differ), `name: flatten` (a shape in the same object) or
/// `name: rest` (the fields no one else read). The macro also makes the shape a `Field`, so another shape can hold it, and a
/// `serde::Deserialize`.
#[macro_export]
macro_rules! json_read {
    (@field $r:ident $f:ident) => { $r.get(stringify!($f))? };
    (@field $r:ident $f:ident default) => { $r.or_default(stringify!($f))? };
    (@field $r:ident $f:ident nullable) => { $r.nullable(stringify!($f))? };
    (@field $r:ident $f:ident flatten) => { $r.flatten()? };
    (@field $r:ident $f:ident rest) => { $r.rest() };
    (@field $r:ident $f:ident $key:literal) => { $r.get($key)? };
    ($ty:ident { $($f:ident $(: $how:tt)?),+ $(,)? }) => {
        impl $crate::read::FromJson for $ty {
            fn from_json(v: &serde_json::Value) -> Result<$ty, $crate::read::ReadError> {
                let mut r = $crate::read::Reader::of(v)?;
                Ok($ty { $($f: $crate::json_read!(@field r $f $($how)?)),+ })
            }
        }
        impl $crate::read::Field for $ty {
            fn read(at: Option<&serde_json::Value>) -> Result<$ty, $crate::read::ReadError> {
                match at {
                    Some(v) => <$ty as $crate::read::FromJson>::from_json(v),
                    None => Err($crate::read::missing()),
                }
            }
        }
        impl<'de> serde::Deserialize<'de> for $ty {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<$ty, D::Error> {
                $crate::read::deserialize(d)
            }
        }
    };
}

/// The error of a field that is not there.
pub fn missing() -> ReadError {
    ReadError::new("the field is missing")
}

/// Read a shape from whatever a `serde` deserializer holds: the value first, then the shape.
pub fn deserialize<'de, D: serde::Deserializer<'de>, T: FromJson>(d: D) -> Result<T, D::Error> {
    let v = <Value as serde::Deserialize>::deserialize(d)?;
    T::from_json(&v).map_err(D::Error::custom)
}

/// Is it zero (`skip_serializing_if` for a number whose default is not written).
pub fn is_zero(n: &i64) -> bool {
    *n == 0
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
