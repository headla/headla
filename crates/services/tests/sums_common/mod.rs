//! Shared by the tests of calculated fields: the collection `sums` with a formula, and how its items are made and read.

#![allow(dead_code)]

#[path = "../collections_common/mod.rs"]
pub mod collections_common;
pub mod owners;

use collections_common::collection_of;
use headla_core::{Caller, Field, FieldType, Key, Query};
use headla_services::NewCollection;
use headla_testkit::Env;
use serde_json::Value;

pub fn field(name: &str, kind: FieldType, formula: Option<&str>) -> Field {
    let mut f = Field::new(name, kind);
    f.formula = formula.map(String::from);
    f
}

/// A collection `sums` of `a`, `b` and the calculated `c`, and a text field `note`.
pub fn sums(c_formula: &str, extra: Vec<Field>) -> NewCollection {
    let mut c = collection_of("sums", "number", "note", false);
    c.fields.extend([
        field("a", FieldType::Integer, None),
        field("b", FieldType::Integer, None),
        field("c", FieldType::Integer, Some(c_formula)),
    ]);
    c.fields.extend(extra);
    c
}

pub async fn get(env: &Env, id: Key, list: &str) -> Value {
    let q = Query::parse(&[("fields".to_string(), list.to_string())]).unwrap();
    let sys = Caller::system(None);
    env.services.items.get("sums", id, &q, &sys).await.unwrap()
}

/// The system caller, once the collection `sums` (with the calculated `c = a + b` and the `extra` fields) exists.
pub async fn world(env: &Env, extra: Vec<Field>) -> Caller {
    let sys = Caller::system(None);
    let new = sums("a + b", extra);
    let schema = &env.services.schema;
    schema.create_collection(new, &sys).await.unwrap();
    sys
}

/// Create an item of `sums` from `body`.
pub async fn add(env: &Env, body: &Value, sys: &Caller) -> Key {
    env.services.items.create("sums", body, sys).await.unwrap()
}
