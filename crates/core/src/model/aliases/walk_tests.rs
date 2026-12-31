//! JSON parameters with a key given twice, read through the aliases (issue #1582). The closest test is
//! `the_fields_sort_and_filter_of_a_query_read_the_old_field_keys` (`aliases_tests.rs`), which reads what each parameter becomes, at the
//! length limit of a function; here a parameter must not become one of its two readings.

use super::super::tests::{snap, NOW};
use super::super::translate;
use crate::items::pairs;
use serde_json::{json, Value};

/// The JSON parameter `name` of a request to an old collection key, as it is given on; `head` is a second old key of `title`.
fn given_on(name: &str, text: &str) -> String {
    let mut s = snap();
    let mut second = s.aliases[2].clone();
    second.old_key = "head".into();
    s.aliases.push(second);
    let sent = pairs(&[(name, text)]);
    let request = ("GET", "/items/posts", Some(sent.as_slice()), None);
    let read = translate(&s, request, NOW, &|_, _, _| true);
    read.and_then(|t| t.query).unwrap().remove(0).1
}

#[test]
fn a_text_with_a_key_given_twice_is_given_on_as_it_was_sent() {
    for (name, text) in [
        ("filter", r#"{"name":{"_eq":"a","_eq":"b"}}"#),
        ("filter", r#"{"name":{"_eq":"a"},"name":{"_eq":"b"}}"#),
        ("aggregate", r#"{"max":["name"],"max":["views"]}"#),
        ("filter", r#"{"name":"#),
    ] {
        assert_eq!(given_on(name, text), text);
    }
}

#[test]
fn two_keys_of_one_field_never_become_one() {
    for (sent, want) in [
        (
            json!({"name": {"_eq": "a"}, "title": {"_eq": "b"}}),
            json!({"name": {"_eq": "a"}, "title": {"_eq": "b"}}),
        ),
        (
            json!({"title": {"_eq": "b"}, "name": {"_eq": "a"}}),
            json!({"title": {"_eq": "b"}, "name": {"_eq": "a"}}),
        ),
        // Two old keys: the first is read, the second stays.
        (
            json!({"head": {"_eq": "a"}, "name": {"_eq": "b"}}),
            json!({"title": {"_eq": "a"}, "name": {"_eq": "b"}}),
        ),
        // One key in two objects is read in both.
        (
            json!({"_or": [{"name": {"_eq": "a"}}, {"title": {"_eq": "b"}}]}),
            json!({"_or": [{"title": {"_eq": "a"}}, {"title": {"_eq": "b"}}]}),
        ),
    ] {
        let now: Value = serde_json::from_str(&given_on("filter", &sent.to_string())).unwrap();
        assert_eq!(now, want, "{sent}");
    }
}
