//! Tests of the labels of linked items beyond the first choices (issue #1121): which are looked up, with what request, and where they go.
//! The closest test is `chips_tests::a_chip_reads_in_the_words_of_the_field_and_the_condition`; it cannot be extended, because it reads a
//! chip whose choices it is handed, and these are about the choices themselves and the request that fetches them.

use super::super::conditions::Class;
use super::super::value::ValueInput;
use super::*;
use crate::api::fake;
use dioxus::core::{Mutation, Mutations};
use serde_json::json;

/// Articles with two links to people: an author and an editor (their keys are numbers).
fn articles() -> CollectionInfo {
    let link = |name: &str| FieldInfo {
        field: name.into(),
        kind: "m2o".into(),
        related: Some("people".into()),
        ..FieldInfo::default()
    };
    CollectionInfo {
        name: "articles".into(),
        fields: vec![
            link("author"),
            link("editor"),
            FieldInfo {
                field: "views".into(),
                kind: "integer".into(),
                ..FieldInfo::default()
            },
        ],
        ..CollectionInfo::default()
    }
}

/// The data model: people are labelled by their name.
fn schema() -> Schema {
    let name = FieldInfo {
        field: "name".into(),
        kind: "string".into(),
        ..FieldInfo::default()
    };
    let people = CollectionInfo {
        name: "people".into(),
        fields: vec![name],
        ..CollectionInfo::default()
    };
    Schema {
        collections: vec![people],
        ..Schema::default()
    }
}

fn filter(field: &str, op: &str, values: &[&str]) -> Filter {
    let values: Vec<String> = values.iter().map(|v| v.to_string()).collect();
    Filter::of(field, op, &values, 0)
}

/// The author's first choice: Mara, whose key is 1.
fn first() -> Relations {
    let mara = ("1".to_string(), "Mara Lindqvist".to_string());
    Relations::from([("author".to_string(), vec![mara])])
}

/// What the value box was asked to draw: the condition, its values and the choices.
type Drawn = (String, Vec<String>, Vec<(String, String)>);

thread_local! { static DRAWN: std::cell::RefCell<Drawn> = const { std::cell::RefCell::new((String::new(), vec![], vec![])) }; }

/// The texts the value box of a link shows, its list closed.
fn value_box(op: &str, values: &[&str], options: &[(String, String)]) -> Vec<String> {
    fn app() -> Element {
        use_context_provider(AppState::for_test);
        let (op, values, options) = DRAWN.with(|d| d.borrow().clone());
        let values = use_signal(move || values);
        rsx! { ValueInput { class: Class::Relation(None), op, values, options, on_enter: |()| {} } }
    }
    let values = values.iter().map(|v| v.to_string()).collect();
    DRAWN.with(|d| *d.borrow_mut() = (op.to_string(), values, options.to_vec()));
    let mut edits = Mutations::default();
    VirtualDom::new(app).rebuild(&mut edits);
    let text = |m: &Mutation| match m {
        Mutation::CreateTextNode { value, .. } => Some(value.clone()),
        _ => None,
    };
    edits.edits.iter().filter_map(text).collect()
}

#[test]
fn only_linked_items_beyond_the_choices_are_looked_up_each_once() {
    let filters = [
        filter("author", "_eq", &["1"]),
        filter("author", "_in", &["1", "301", "302"]),
        filter("author", "_eq", &["301"]),
        filter("author", "_eq", &["no key!"]),
        filter("editor", "_is_null", &[]),
        filter("views", "_eq", &["7"]),
    ];
    let keys = vec!["301".to_string(), "302".to_string()];
    assert_eq!(
        missing(&articles(), &filters, &first()),
        vec![("author".to_string(), keys)]
    );
    assert!(missing(&articles(), &filters[..1], &first()).is_empty());
    // Another spelling of a key is that key: listed already, or asked for once in its one spelling. A one-to-one is a link too (issue #1165).
    let mut info = articles();
    info.fields[1].kind = "o2o".into();
    let spelled = [
        filter("author", "_in", &["001", "0301", " 301"]),
        filter("editor", "_eq", &["0303"]),
    ];
    assert_eq!(
        missing(&info, &spelled, &first()),
        vec![
            ("author".to_string(), vec!["301".to_string()]),
            ("editor".to_string(), vec!["303".to_string()])
        ]
    );
}

// The closest test is `the_missing_items_are_asked_for_by_key_and_join_the_choices`; it cannot be extended, because it reads the choices the
// answer gives, and this reads them before there is one (issue #1165).
#[test]
fn a_key_is_offered_as_its_own_label_until_the_answer_comes() {
    let of = |id: &str, label: &str| (id.to_string(), label.to_string());
    let filters = [filter("author", "_in", &["1", "0301"])];
    let choices = |first: Relations, found: Relations| {
        offered(&articles(), &filters, first, found)["author"].clone()
    };
    let none = Relations::new;
    // Nothing has come yet, then the first choices, then the look-up.
    assert_eq!(choices(none(), none()), [of("1", "1"), of("301", "301")]);
    let mara = of("1", "Mara Lindqvist");
    assert_eq!(choices(first(), none()), [mara.clone(), of("301", "301")]);
    let found = Relations::from([("author".to_string(), vec![of("301", "Ines Duarte")])]);
    let all = choices(first(), found);
    assert_eq!(all, [mara, of("301", "Ines Duarte")]);
}

#[test]
fn the_missing_items_are_asked_for_by_key_and_join_the_choices() {
    let keys = vec!["301".to_string(), "302".to_string()];
    let missing = vec![
        ("author".to_string(), keys),
        ("editor".to_string(), vec!["303".to_string()]),
    ];
    // The person may not read 302: the answer leaves it out.
    fake::answer(200, json!({"data": [{"id": 301, "name": "Ines Duarte"}]}));
    fake::answer(200, json!({"data": [{"id": 303, "name": "Olu Bassey"}]}));
    let found = fake::run(|st| looked_up(st, articles(), schema(), missing)).unwrap_or_default();
    let asked: Vec<String> = fake::asked().into_iter().map(|a| a.path).collect();
    let by_key = "%7B%22id%22%3A%7B%22_in%22%3A%5B%22301%22%2C%22302%22%5D%7D%7D";
    assert_eq!(
        asked,
        [
            format!("/items/people?limit=2&sort=id&filter={by_key}"),
            "/items/people?limit=1&sort=id&filter=%7B%22id%22%3A%7B%22_in%22%3A%5B%22303%22%5D%7D%7D".to_string()
        ],
        "one request for each link field"
    );
    let twice = joined(joined(first(), found.clone()), found.clone());
    let all = joined(first(), found);
    assert_eq!(twice, all, "an item is among the choices once");
    let ines = ("301".to_string(), "Ines Duarte".to_string());
    let unread = ("302".to_string(), "302".to_string());
    assert_eq!(
        all["author"],
        [first()["author"][0].clone(), ines, unread],
        "an item the person may not read is offered by its key"
    );
    let olu = ("303".to_string(), "Olu Bassey".to_string());
    assert_eq!(all["editor"], [olu], "each link gets its own items");
}

// The closest test is the one above; it cannot be extended, because it reads the choices, and this reads the value box they are drawn in.
#[test]
fn the_value_box_shows_what_the_chip_shows_for_a_found_item_and_for_an_unreadable_one() {
    let missing = vec![(
        "author".to_string(),
        vec!["301".to_string(), "302".to_string()],
    )];
    fake::answer(200, json!({"data": [{"id": 301, "name": "Ines Duarte"}]}));
    let found = fake::run(|st| looked_up(st, articles(), schema(), missing)).unwrap_or_default();
    let options = joined(first(), found)["author"].clone();
    assert!(value_box("_eq", &["301"], &options).contains(&"Ines Duarte".to_string()));
    assert!(value_box("_eq", &["302"], &options).contains(&"302".to_string()));
    let several = value_box("_in", &["301", "302"], &options);
    assert!(several.contains(&"Ines Duarte".to_string()), "{several:?}");
    assert!(several.contains(&"302".to_string()), "{several:?}");
}

// The closest test is `the_missing_items_are_asked_for_by_key_and_join_the_choices`; it cannot be extended, because its two requests succeed.
#[test]
fn a_look_up_that_fails_keeps_the_keys() {
    let missing = vec![("author".to_string(), vec!["301".to_string()])];
    fake::answer(500, json!({"errors": [{"message": "down"}]}));
    let found = fake::run(|st| looked_up(st, articles(), schema(), missing)).unwrap_or_default();
    assert_eq!(found["author"], [("301".to_string(), "301".to_string())]);
}
