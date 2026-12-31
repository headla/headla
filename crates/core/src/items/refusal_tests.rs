//! Tests of [`shape_refusal`] on the errors of the JSON library and of our own types. The closest test is `bodies` in
//! `crates/api/src/http/extract/json_tests.rs`; it cannot be extended, because it reads whole request bodies and stands in another crate
//! than the function.

use super::{shape_refusal, told, told_each, told_names};
use crate::model::key_kinds::KeyKind;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

/// What a `T` made of `sent` is refused with.
fn said<T: DeserializeOwned>(sent: Value) -> Option<String> {
    let read = serde_json::from_value::<T>(sent);
    read.err().map(|e| shape_refusal(&e))
}

#[test]
fn a_refusal_repeats_the_first_64_characters_of_a_sent_text() {
    let first = "é".repeat(64);
    let own = said::<KeyKind>(json!("é".repeat(1000)));
    assert_eq!(own, Some(format!("\"{first}…\" is not a kind of key")));
    let text = said::<u8>(json!("é".repeat(1000)));
    let words = format!("invalid type: string \"{first}…\", expected u8");
    assert_eq!(text, Some(words));
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Strict {
        #[serde(rename = "a")]
        _a: Option<u8>,
    }
    let field = said::<Strict>(json!({"é".repeat(1000): 1}));
    assert_eq!(
        field,
        Some(format!("unknown field `{first}…`, expected `a`"))
    );
    // A short text is told whole, and an error that names no text stays as it is.
    let short = said::<KeyKind>(json!("x"));
    assert_eq!(short.as_deref(), Some("\"x\" is not a kind of key"));
    let number = said::<bool>(json!(1));
    let words = "invalid type: integer `1`, expected a boolean";
    assert_eq!(number.as_deref(), Some(words));
    let null = said::<bool>(Value::Null);
    let words = "invalid type: null, expected a boolean";
    assert_eq!(null.as_deref(), Some(words));
    // A text cannot pass its own quote off as the last one; the library writes the quotes of the text with a backslash.
    let forged = said::<u8>(json!("\", expected ".repeat(9)));
    let words = told(&"\\\", expected ".repeat(9));
    let words = format!("invalid type: string \"{words}\", expected u8");
    assert_eq!(forged, Some(words));
}

// The closest test is the one above, on the errors of the JSON library; a list of choices is no such error (issue #1705).
#[test]
fn each_choice_of_a_list_is_cut_by_itself() {
    let choices = ["draft".to_string(), "é".repeat(65), "é".repeat(64)];
    let (cut, whole) = (format!("{}…", "é".repeat(64)), "é".repeat(64));
    assert_eq!(told_each(&choices), format!("draft, {cut}, {whole}"));
    // Twenty choices are all told; the rest of a longer list is counted (issue #1754).
    let twenty = vec!["x".to_string(); 20];
    let told_all = format!("{}x", "x, ".repeat(19));
    assert_eq!(told_each(&twenty), told_all);
    let longer = vec!["x".to_string(); 21];
    assert_eq!(told_each(&longer), format!("{told_all} and 1 more"));
    // Names stand in quotes, and are cut and counted the same (issue #1794).
    let names = format!("\"draft\", \"{cut}\", \"{whole}\"");
    assert_eq!(told_names(&choices), names);
    let quoted = format!("{}\"x\" and 2 more", "\"x\", ".repeat(19));
    assert_eq!(told_names(&["x"; 22]), quoted);
    assert_eq!(told_names::<&str>(&[]), "");
}
