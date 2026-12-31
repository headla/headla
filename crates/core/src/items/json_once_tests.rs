//! Tests of the rule that a key stands once in each object of a JSON query parameter, asked through [`Query::parse`], and of a body. The closest tests
//! are `bad_parameters_are_refused` (`query_tests.rs`), which sees only that something is refused, and those of `repeated_tests.rs`,
//! whose rule reads the names of the parameters and never their JSON; neither can say which key is named or what stays allowed.

use super::{json_body, Once};
use crate::error::ApiError;
use crate::items::{pairs, Query};
use serde::de::value::{BytesDeserializer, Error};
use serde::Deserialize;
use serde_json::{json, Value};

/// The refusal of the parameter `name` with the JSON `text`; none when the query is read.
fn refused(name: &str, text: &str) -> Option<String> {
    match Query::parse(&pairs(&[(name, text)])) {
        Ok(_) => None,
        Err(ApiError::InvalidQuery(m)) => Some(m.to_string()),
        Err(other) => panic!("another error: {other:?}"),
    }
}

#[test]
fn a_second_key_in_one_object_is_refused_and_named() {
    for (name, text, key) in [
        (
            "filter",
            r#"{"slug":{"_eq":"a"},"slug":{"_eq":"b"}}"#,
            "slug",
        ),
        ("filter", r#"{"slug":{"_eq":"a","_eq":"b"}}"#, "_eq"),
        ("filter", r#"{"slug":{"_eq":"a","_eq":"a"}}"#, "_eq"),
        ("filter", r#"{"id":{"_gt":1,"_lt":9,"_gt":2}}"#, "_gt"),
        (
            "filter",
            r#"{"_or":[{"id":{"_eq":1}},{"id":{"_eq":2,"_eq":3}}]}"#,
            "_eq",
        ),
        // The same key in another spelling: the JSON escape `\u0065` is an `e`, so `_\u0065q` is `_eq`.
        ("filter", r#"{"slug":{"_eq":"a","_\u0065q":"b"}}"#, "_eq"),
        ("aggregate", r#"{"sum":["views"],"sum":["id"]}"#, "sum"),
        ("aggregate", r#"{"count":{"a":1,"a":2}}"#, "a"),
    ] {
        let said = refused(name, text).unwrap_or_default();
        let start = format!("\"{name}\" has the key \"{key}\" more than once in one object");
        assert!(said.starts_with(&start), "{text}: {said}");
    }
}

#[test]
fn the_same_key_in_two_objects_stays_allowed() {
    for text in [
        r#"{"_and":[{"id":{"_gt":1}},{"id":{"_gt":2}}]}"#,
        r#"{"_or":[{"slug":{"_eq":"a"}},{"slug":{"_eq":"b"}}]}"#,
        r#"{"slug":{"_eq":"a"},"status":{"_eq":"b"}}"#,
        r#"{"author":{"author":{"_eq":1}}}"#,
    ] {
        assert_eq!(refused("filter", text), None, "{text}");
    }
}

#[test]
fn every_kind_of_value_is_read_as_it_is_written() {
    let text = r#"{"n":null,"b":[true,false],"a":[null,-3,18446744073709551615,1.5,"x","\n"],"o":{},"l":[]}"#;
    let filter = Query::parse(&pairs(&[("filter", text)])).map(|q| q.filter);
    let expected = json!({"n": null, "b": [true, false], "a": [null, -3, u64::MAX, 1.5, "x", "\n"], "o": {}, "l": []});
    assert_eq!(filter, Ok(Some(expected)));
}

#[test]
fn text_that_is_no_json_is_still_told_apart_from_a_second_key() {
    let deep = format!("{}{}", r#"{"a":"#.repeat(200), "1");
    for text in [
        "{",
        r#"{"a":1} x"#,
        r#"{"a":1e999}"#,
        "{1:2}",
        deep.as_str(),
    ] {
        let said = refused("filter", text).unwrap_or_default();
        let start = "\"filter\" is not valid JSON: ";
        assert!(said.starts_with(start), "{text}: {said}");
    }
}

#[test]
fn a_value_json_does_not_have_is_refused_with_what_is_expected() {
    let bytes = BytesDeserializer::<Error>::new(b"x");
    let said = Once::deserialize(bytes).map(Value::from);
    let said = said.map_err(|e| e.to_string());
    assert!(
        matches!(&said, Err(m) if m.ends_with("expected a JSON value")),
        "{said:?}"
    );
}

/// What `body` is refused with.
fn body_refused(body: &str) -> String {
    match json_body(body.as_bytes()) {
        Err(ApiError::InvalidPayload(m)) => m.to_string(),
        other => panic!("{body}: {other:?}"),
    }
}

// Closest test: `a_second_key_in_one_object_is_refused_and_named`. It cannot be extended: it asks the query parser, which refuses with
// another error, and a body also is a list or holds the words of any route.
#[test]
fn a_second_key_in_one_object_of_a_body_is_refused_and_named() {
    for (body, key) in [
        (r#"{"title":"a","title":"b"}"#, "title"),
        (r#"{"title":"a","title":"a"}"#, "title"),
        (r#"{"title":"a","author":{"name":"x","name":"y"}}"#, "name"),
        (r#"[{"id":1},{"id":2,"slug":"a","slug":"b"}]"#, "slug"),
        // The same key in another spelling.
        (r#"{"title":"a","t\u0069tle":"b"}"#, "title"),
    ] {
        let said = body_refused(body);
        let start = format!("The body has the key \"{key}\" more than once in one object");
        assert!(said.starts_with(&start), "{body}: {said}");
    }
    // A key is told whole up to 64 characters (not bytes) and cut after them, so the refusal of a body of many megabytes is short.
    for (key, told) in [
        ("é".repeat(64), "é".repeat(64)),
        ("é".repeat(65), format!("{}…", "é".repeat(64))),
        ("k".repeat(1_000_000), format!("{}…", "k".repeat(64))),
    ] {
        let said = body_refused(&format!(r#"{{"{key}":1,"{key}":2}}"#));
        let start = format!("The body has the key \"{told}\" more than once in one object");
        assert!(said.starts_with(&start), "{} bytes", said.len());
        assert!(said.len() < 300, "{} bytes", said.len());
    }
    // The same key in two objects is no second one.
    for body in [
        json!([{"title": "a"}, {"title": "b"}]),
        json!({"name": "a", "author": {"name": "b"}, "tags": [null, 1.5, true]}),
        Value::Null,
    ] {
        assert_eq!(json_body(body.to_string().as_bytes()), Ok(body));
    }
}

// Closest test: `text_that_is_no_json_is_still_told_apart_from_a_second_key`. It cannot be extended: a filter keeps the marker as a key
// like any other and refuses it as an unknown field, while a body is read again by the JSON library, which looks for the marker.
#[test]
fn a_body_that_is_no_json_or_hides_json_in_a_text_is_refused() {
    // The JSON library would read the text under the marker as a part of the body, with its second key.
    let hidden = r#"{"$serde_json::private::RawValue":"{\"title\":\"a\",\"title\":\"b\"}"}"#;
    for body in [
        "{".to_string(),
        r#"{"a":1} x"#.to_string(),
        hidden.to_string(),
        format!("[1,{hidden}]"),
        format!(r#"{{"id":1,"author":{hidden}}}"#),
    ] {
        let said = body_refused(&body);
        assert!(
            said.starts_with("Body is not valid JSON: "),
            "{body}: {said}"
        );
    }
}
