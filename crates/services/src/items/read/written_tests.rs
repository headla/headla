//! How many items an answer writes, those shown in others included (issue #1565): a target that many rows show is read once and written into
//! each of them, so the number of rows read does not bound the answer.
//!
//! Closest test: `the_lists_of_an_answer_hold_together_at_most_as_many_items_as_an_answer` (`relation_fields_tests.rs`), which counts the lists
//! of the answer. It cannot be extended: no field of its posts and comments holds one item twice, and this number passes the one of the
//! lists only when each item shows several others that are no lists.

use super::fixture_tests::{collection, relation};
use crate::testing::{grant, role, services, Fakes};
use crate::Services;
use headla_core::*;
use serde_json::{json, Value};

/// `people`, each with a `note` and with a `chief` and a `deputy` who are people: person 1 is both of their own, and of everybody else.
fn people(count: i64) -> (Services, Fakes) {
    let fields = vec![
        relation("chief", "people"),
        relation("deputy", "people"),
        Field::new("note", FieldType::Text),
    ];
    let (s, f) = services(Snapshot {
        collections: vec![collection("people", fields)],
        roles: vec![role(ANON_ROLE, false)],
        grants: vec![grant(ANON_ROLE, "people", "select", "allow")],
        ..Default::default()
    });
    let row = |id: i64| match json!({"id": id, "chief": 1, "deputy": 1}) {
        Value::Object(row) => ("people".to_string(), Key::from(id), row),
        _ => unreachable!("an object"),
    };
    f.items.rows.lock().unwrap().extend((1..=count).map(row));
    (s, f)
}

/// The people as a visitor reads them with `fields`, on a server whose lists hold `max` items.
async fn read(s: &Services, max: i64, fields: &[&str]) -> ApiResult<Value> {
    let q = Query {
        fields: fields.iter().map(|f| f.to_string()).collect(),
        max_limit: MaxLimit::from_text(Some(&max.to_string())).unwrap(),
        ..Query::default()
    };
    let read = s.items.list("people", &q, &Caller::anon()).await;
    read.map(|(data, _)| data)
}

/// A person, their two and the two of each: seven items.
const SEVEN: [&str; 4] = [
    "chief.chief.id",
    "chief.deputy.id",
    "deputy.chief.id",
    "deputy.deputy.id",
];

#[tokio::test]
async fn an_answer_writes_at_most_ten_times_the_items_of_a_list() {
    let (s, _) = people(10);
    let data = read(&s, 7, &SEVEN).await.unwrap();
    let two = json!({"chief": {"id": 1}, "deputy": {"id": 1}});
    assert_eq!(data[9], json!({"chief": two, "deputy": two}));
    assert_eq!(data.as_array().map(Vec::len), Some(10), "seventy items");

    let (s, _) = people(11);
    let refused = read(&s, 7, &SEVEN).await;
    let Err(ApiError::TooManyItems(why)) = refused else {
        panic!("seventy-seven items: {refused:?}");
    };
    for word in ["\"deputy\"", " 70 items", "\"after\"", "/export/"] {
        assert!(why.contains(word), "{word}: {why}");
    }
    // The items alone are no reason: only what is written into them.
    assert!(read(&s, 1, &["id", "chief"]).await.is_ok());
}

#[tokio::test]
async fn a_list_of_the_largest_size_with_one_item_for_each_is_answered() {
    let (s, f) = people(MAX_LIMIT);
    let data = read(&s, MAX_LIMIT, &["id", "chief.id"]).await.unwrap();
    assert_eq!(data.as_array().map(Vec::len), Some(10_000));
    assert_eq!(data[9_999], json!({"id": 10_000, "chief": {"id": 1}}));
    assert_eq!(*f.items.target_reads.lock().unwrap(), ["people [1]"]);
}

// Closest test: `an_answer_writes_at_most_ten_times_the_items_of_a_list`, whose items are small: here a few items are too much, because of
// the text they hold (issue #1632).
#[tokio::test]
async fn the_items_shown_in_others_take_at_most_64_mb_together() {
    let with_a_long_note = |count: i64| {
        let (s, f) = people(count);
        let long = json!("x".repeat(10_000_000));
        f.items.rows.lock().unwrap()[0]
            .2
            .insert("note".into(), long);
        s
    };
    let six = with_a_long_note(6);
    // The note of person 1 itself is no reason, only the copies of it: 60 MB in six people, at any depth.
    for field in ["chief.note", "chief.chief.note"] {
        let data = read(&six, MAX_LIMIT, &["note", field]).await.unwrap();
        assert_eq!(data.as_array().map(Vec::len), Some(6), "{field}");
    }
    for (count, fields, named) in [
        (7, &["chief.note"][..], "chief"),
        (7, &["chief.chief.note"][..], "chief"),
        (4, &["chief.note", "deputy.note"][..], "chief"),
        (7, &["chief.id", "deputy.note"][..], "deputy"),
    ] {
        let refused = read(&with_a_long_note(count), MAX_LIMIT, fields).await;
        let Err(ApiError::TooManyItems(why)) = refused else {
            panic!("{fields:?}: 70 MB or more are answered");
        };
        for word in [&format!("\"{named}\""), " 64 MB", "\"after\"", "/export/"] {
            assert!(why.contains(word), "{word}: {why}");
        }
    }
}

/// Seven people, each their own chief, with a note of 10 MB each.
fn long_notes() -> Services {
    let (s, f) = people(7);
    for row in f.items.rows.lock().unwrap().iter_mut() {
        let note = json!("x".repeat(10_000_000));
        row.2
            .extend([("note".into(), note), ("chief".into(), row.1.to_value())]);
    }
    s
}

// Closest test: `the_items_shown_in_others_take_at_most_64_mb_together`, in which one item is copied into others: here each item is read
// once, and it is the rows themselves that are too much (issue #1687).
#[tokio::test]
async fn the_items_of_a_list_and_those_a_field_reads_take_at_most_64_mb_too() {
    let s = long_notes();
    for (fields, word) in [
        (&["note"][..], "\"limit\""),
        (&["*"][..], "\"limit\""),
        (&["id", "chief.note"][..], "\"chief\""),
        (&["id", "chief.chief.note"][..], "\"chief\""),
    ] {
        let refused = read(&s, MAX_LIMIT, fields).await;
        let Err(ApiError::TooManyItems(why)) = refused else {
            panic!("{fields:?}: 70 MB are answered");
        };
        assert!(why.contains(" 64 MB") && why.contains(word), "{why}");
    }
    let fewer = read(&s, MAX_LIMIT, &["id", "chief.id"]).await.unwrap();
    assert_eq!(fewer[6], json!({"id": 7, "chief": {"id": 7}}));
}

// Closest test: `the_items_of_a_list_and_those_a_field_reads_take_at_most_64_mb_too`, which reads lists: the answer of a write names its
// items, and one that is named twice is there twice.
#[tokio::test]
async fn the_items_a_write_answers_count_each_time_they_are_named() {
    let s = long_notes();
    let back = async |ids: &[i64], field: &str| {
        let ids: Vec<Key> = ids.iter().map(|id| Key::from(*id)).collect();
        let q = Query {
            fields: vec![field.into()],
            ..Query::default()
        };
        let read = s.items.read_back("people", &ids, &q, &Caller::anon()).await;
        read.map(|items| items.len()).map_err(|e| e.code())
    };
    let too_much = Err(ApiError::TooManyItems(String::new()).code());
    assert_eq!(back(&[1, 2, 3, 3, 2, 1], "note").await, Ok(6));
    assert_eq!(back(&[1, 2, 3, 3, 2, 1, 1], "note").await, too_much);
    assert_eq!(back(&[1, 2, 3, 4, 5, 6, 7], "note").await, too_much);
    assert_eq!(back(&[1, 2, 3, 3, 2, 1, 1], "id").await, Ok(7));
}

// Closest test: `the_items_of_a_list_and_those_a_field_reads_take_at_most_64_mb_too`, in which one read alone is too much: here each read fits,
// and it is all of them together that do not (issue #1731). The answers would be refused either way, so what counts is which reads were made.
#[tokio::test]
async fn the_reads_of_every_field_and_level_count_together() {
    let (s, f) = people(3);
    for (row, chief) in f.items.rows.lock().unwrap().iter_mut().zip([2, 3, 3]) {
        let note = json!("x".repeat(40_000_000));
        let people = [("chief", json!(chief)), ("deputy", json!(1))];
        row.2.insert("note".into(), note);
        row.2.extend(people.map(|(name, key)| (name.into(), key)));
    }
    let first = async |fields: &[&str]| {
        let q = Query {
            fields: fields.iter().map(|f| f.to_string()).collect(),
            ..Query::default()
        };
        let one = Key::from(1);
        s.items.get("people", one, &q, &Caller::anon()).await
    };
    for (fields, named, reads) in [
        // Another field of the same level: the chief of the deputy is never read.
        (
            &["chief.note", "deputy.note", "deputy.chief.id"][..],
            "\"deputy\"",
            ["people [2]", "people [1]"],
        ),
        // The next level: the chief of the chief of the chief is never read.
        (
            &["chief.note", "chief.chief.note", "chief.chief.chief.id"][..],
            "\"chief\"",
            ["people [2]", "people [3]"],
        ),
    ] {
        f.items.target_reads.lock().unwrap().clear();
        let Err(ApiError::TooManyItems(why)) = first(fields).await else {
            panic!("{fields:?}: 80 MB are answered");
        };
        assert!(why.contains(" 64 MB") && why.contains(named), "{why}");
        assert_eq!(*f.items.target_reads.lock().unwrap(), reads, "{fields:?}");
    }
    // The count is the one of an answer: the next answer starts at nothing.
    for _ in 0..2 {
        let read = first(&["chief.note", "deputy.id"]).await.unwrap();
        assert_eq!(read["deputy"], json!({"id": 1}));
    }
}

// Closest test: `hits_with_long_texts_are_found_and_there_are_fewer_of_them` (`tests/search_everywhere.rs`), in which a smaller list fits: here
// not even one item does, which no search asks for.
#[tokio::test]
async fn a_list_that_has_to_fit_is_read_with_half_the_items_down_to_one() {
    let (s, f) = people(1);
    let note = json!("x".repeat(70_000_000));
    f.items.rows.lock().unwrap()[0]
        .2
        .insert("note".into(), note);
    let q = Query {
        fields: vec!["chief.note".into()],
        limit: 5,
        ..Query::default()
    };
    let read = s.items.list_that_fits("people", &q, &Caller::anon()).await;
    assert!(matches!(read, Err(ApiError::TooManyItems(_))), "{read:?}");
    let reads = f.items.target_reads.lock().unwrap().len();
    assert_eq!(reads, 3, "five items, two and one");
}
