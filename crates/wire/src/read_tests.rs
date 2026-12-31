//! Reading shapes from JSON with `json_read!`: the fields, the defaults, `null`, the kind of a value and the error that says which field.

use super::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Debug, Default, PartialEq, Serialize)]
struct Probe {
    id: i64,
    name: String,
    note: Option<String>,
    tags: Vec<String>,
    size: u32,
    kind: String,
    picture: Option<Option<String>>,
    extra: Map<String, Value>,
}

json_read!(Probe {
    id,
    name,
    note,
    tags: default,
    size: default,
    kind: "type",
    picture: nullable,
    extra: rest
});

fn read(v: Value) -> Result<Probe, String> {
    Probe::from_json(&v).map_err(|e| e.to_string())
}

#[test]
fn fields_are_read_by_their_key_with_defaults_for_what_is_left_out() {
    let p = read(json!({"id": 3, "name": "a", "type": "x", "unknown": 1, "tags": ["t"]})).unwrap();
    assert_eq!((p.id, p.name.as_str(), p.kind.as_str()), (3, "a", "x"));
    assert_eq!((p.note, p.size, p.tags), (None, 0, vec!["t".to_string()]));
    assert_eq!(
        p.extra.get("unknown"),
        Some(&json!(1)),
        "what no field read is kept"
    );
    assert!(!p.extra.contains_key("id"));
}

#[test]
fn left_out_and_null_differ_for_a_nullable_field_and_agree_for_an_option() {
    let base = json!({"id": 1, "name": "a", "type": "x"});
    assert_eq!(read(base.clone()).unwrap().picture, None);
    let mut with_null = base.clone();
    with_null["picture"] = Value::Null;
    assert_eq!(read(with_null).unwrap().picture, Some(None));
    let mut with_text = base.clone();
    with_text["picture"] = json!("a.png");
    with_text["note"] = Value::Null;
    let p = read(with_text).unwrap();
    assert_eq!((p.picture, p.note), (Some(Some("a.png".into())), None));
}

#[test]
fn a_value_of_the_wrong_kind_or_a_missing_field_says_which_field() {
    let err = |v: Value| read(v).unwrap_err();
    assert_eq!(
        err(json!({"name": "a", "type": "x"})),
        "id: the field is missing"
    );
    assert_eq!(
        err(json!({"id": "7", "name": "a", "type": "x"})),
        "id: expected a whole number, found text"
    );
    assert_eq!(
        err(json!({"id": 1, "name": null, "type": "x"})),
        "name: expected text, found null"
    );
    assert_eq!(
        err(json!({"id": 1, "name": "a", "type": "x", "tags": ["a", 2]})),
        "tags: 1: expected text, found a number"
    );
    assert_eq!(
        err(json!({"id": 1, "name": "a", "type": "x", "size": -1})),
        "size: the number is out of range"
    );
    assert_eq!(err(json!([1])), "expected an object, found a list");
}

#[test]
fn the_shape_is_a_serde_deserialize_that_says_the_same() {
    let p: Probe = serde_json::from_str(r#"{"id":1,"name":"a","type":"x"}"#).unwrap();
    assert_eq!(p.id, 1);
    let bad = serde_json::from_str::<Probe>(r#"{"id":"1","name":"a","type":"x"}"#).unwrap_err();
    assert!(
        bad.to_string().contains("id: expected a whole number"),
        "{bad}"
    );
    #[derive(Deserialize)]
    struct Holder {
        inner: Probe,
    }
    let h: Holder = serde_json::from_str(r#"{"inner":{"id":2,"name":"b","type":"y"}}"#).unwrap();
    assert_eq!(h.inner.id, 2);
}

#[test]
fn numbers_read_as_the_derive_read_them() {
    assert_eq!(
        <f64 as Field>::read(Some(&json!(3))),
        Ok(3.0),
        "a whole number is a decimal too"
    );
    assert_eq!(<u64 as Field>::read(Some(&json!(7))), Ok(7));
    assert!(<u64 as Field>::read(Some(&json!(-7))).is_err());
    assert_eq!(<u16 as Field>::read(Some(&json!(587))), Ok(587));
    assert!(<u16 as Field>::read(Some(&json!(70000))).is_err());
}
