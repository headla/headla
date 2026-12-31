//! Tests of the JSON body reader: what is a JSON type, and what a bad body is refused with.

use super::super::caller::sent_by;
use super::{is_json, parse, JsonBody};
use axum::body::Body;
use axum::extract::{FromRequest, Request};
use headla_core::model::key_kinds::KeyKind;
use headla_core::{ApiError as CoreError, Caller};
use serde::de::{Deserializer, Error, IgnoredAny, Visitor};
use serde::Deserialize;
use serde_json::Value;

/// The parser's 400 INVALID_BODY refusal, not any other error (such as a body size limit).
fn is_invalid_body(err: &CoreError) -> bool {
    matches!(err, CoreError::InvalidPayload(m) if m.starts_with("Body is not valid JSON"))
        && err.status() == 400
        && err.code() == "INVALID_BODY"
}

#[test]
fn only_json_media_types_are_json() {
    for ok in [
        "application/json",
        "Application/JSON",
        "application/json; charset=utf-8",
        " application/json ;charset=UTF-8",
        "application/merge-patch+json",
        "application/problem+json",
    ] {
        assert!(is_json(Some(ok)), "{ok}");
    }
    for bad in [
        "text/plain",
        "application/x-www-form-urlencoded",
        "multipart/form-data; boundary=x",
        "text/json",
        "application/+json",
        "application/jsonx",
        "application/xml+jsonish",
        "",
    ] {
        assert!(!is_json(Some(bad)), "{bad}");
    }
    assert!(!is_json(None));
}

#[test]
fn bodies() {
    assert!(parse::<Value>(b"  ").is_err());
    assert!(parse::<Value>(b"{bad").is_err());
    assert_eq!(parse::<Value>(b"[1]").ok(), Some(serde_json::json!([1])));
    // Deeply nested input is refused with a 400, not a crash of the server (stack overflow).
    for deep in [plain_nesting(), raw_value_nesting(400)] {
        let err = parse::<Value>(deep.as_bytes()).err();
        assert!(err.as_ref().is_some_and(is_invalid_body), "{err:?}");
    }
    // A second key is refused before the type is read, so also where the type has no place for it.
    for err in [
        parse::<Value>(br#"{"a":{"b":1,"b":2}}"#).err(),
        parse::<Vec<IgnoredAny>>(br#"[{"b":1,"b":2}]"#).err(),
    ] {
        let said = err.map(|e| e.to_string()).unwrap_or_default();
        assert!(said.contains("the key \"b\" more than once"), "{said}");
    }
    // The right JSON of another shape than the route reads.
    let shape = parse::<Vec<u8>>(b"{}").err();
    assert!(shape.as_ref().is_some_and(is_invalid_body), "{shape:?}");
    let said = shape.map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains("at line 1 column"), "{said}");
    a_text_of_the_body_is_told_short();
    // The route gets the texts that the check has read: the body is not read a second time.
    let texts = parse::<Vec<Moved>>(br#"["a","b"]"#).map(|l| l.len());
    assert_eq!(texts, Ok(2));
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct Strict {
    a: Option<u8>,
    b: Option<u8>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    X,
    Y,
}

/// The part of `bodies` on long texts (issue #1685).
fn a_text_of_the_body_is_told_short() {
    // A refusal repeats at most 64 characters of a text of the body, whatever the text holds, and all of a shorter one.
    for (sent, told) in [
        ("k".repeat(1_000_000), format!("{}…", "k".repeat(64))),
        ("é".repeat(65), format!("{}…", "é".repeat(64))),
        ("é".repeat(64), "é".repeat(64)),
        (
            "`, expected ".repeat(9),
            format!("{}`, e…", "`, expected ".repeat(5)),
        ),
    ] {
        let value = parse::<Vec<u8>>(format!(r#"["{sent}"]"#).as_bytes()).err();
        let field = parse::<Strict>(format!(r#"{{"{sent}":1}}"#).as_bytes()).err();
        let kind = parse::<Vec<Kind>>(format!(r#"["{sent}"]"#).as_bytes()).err();
        let own = parse::<Vec<KeyKind>>(format!(r#"["{sent}"]"#).as_bytes()).err();
        for (err, words) in [
            (own, format!("\"{told}\" is not a kind of key at")),
            (
                value,
                format!("invalid type: string \"{told}\", expected u8 at"),
            ),
            (
                field,
                format!("unknown field `{told}`, expected `a` or `b` at"),
            ),
            (
                kind,
                format!("unknown variant `{told}`, expected `x` or `y` at"),
            ),
        ] {
            let said = err.map(|e| e.to_string()).unwrap_or_default();
            let start = format!("Body is not valid JSON: {words} line 1 column ");
            assert!(said.contains(&start), "{} bytes, not {start}", said.len());
            assert!(said.len() < 300, "{} bytes", said.len());
        }
    }
    // A text cannot pass its own quote off as the last one.
    let quotes = serde_json::json!(["\", expected ".repeat(100_000)]).to_string();
    for err in [
        parse::<Vec<u8>>(quotes.as_bytes()).err(),
        parse::<Vec<KeyKind>>(quotes.as_bytes()).err(),
    ] {
        let said = err.map(|e| e.to_string()).unwrap_or_default();
        assert!(said.contains("at line 1 column"), "{} bytes", said.len());
        assert!(said.len() < 300, "{} bytes", said.len());
    }
}

/// A text that is read only when it is handed over as it is: a reader of the bytes gives a borrowed one, which is refused.
struct Moved;

impl<'de> Deserialize<'de> for Moved {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Owned;
        impl Visitor<'_> for Owned {
            type Value = Moved;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a text that was already read")
            }

            fn visit_str<E: Error>(self, _: &str) -> Result<Moved, E> {
                Err(E::custom("the body was read a second time"))
            }

            fn visit_string<E: Error>(self, _: String) -> Result<Moved, E> {
                Ok(Moved)
            }
        }
        from.deserialize_string(Owned)
    }
}

// Closest test: `bodies`, which checks `parse` alone. It cannot be extended: `from_request` is
// async, and this test runs the deep input through the whole request path (body read, type
// check, parse) as a handler receives it.
#[tokio::test]
async fn deep_bodies_are_refused_on_the_request_path() {
    for deep in [plain_nesting(), raw_value_nesting(400)] {
        let req = Request::builder()
            .method("POST")
            .header("content-type", "application/json")
            .body(Body::from(deep))
            .ok();
        let Some(req) = req else {
            panic!("the test request could not be built");
        };
        // Somebody who is signed in: a visitor may send less than the larger one of them has.
        let (mut parts, body) = req.into_parts();
        parts.extensions = sent_by(Caller::system(Some("ada".into())));
        let req = Request::from_parts(parts, body);
        let err = JsonBody::<Value>::from_request(req, &()).await.err();
        assert!(
            err.as_ref().is_some_and(|e| is_invalid_body(&e.0)),
            "{err:?}"
        );
    }
}

/// 10 000 plain brackets, far past the nesting limit.
fn plain_nesting() -> String {
    format!("{}1{}", "[".repeat(10_000), "]".repeat(10_000))
}

/// Input that went around the nesting limit through the raw-value marker key
/// (RUSTSEC-2026-0650): each layer hides 120 more levels inside a string.
fn raw_value_nesting(layers: usize) -> String {
    let mut nested = "1".to_string();
    for _ in 0..layers {
        let text = format!("{}{nested}{}", "[".repeat(120), "]".repeat(120))
            .replace('\\', "\\u005c")
            .replace('"', "\\u0022");
        nested = format!(r#"{{"$serde_json::private::RawValue":"{text}"}}"#);
    }
    nested
}
