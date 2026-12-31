//! Tests of what is said at the fields of the item form: required values, wrong kinds, and the reasons of a refused save.

use super::*;
use crate::api::FieldProblem;
use crate::presentation::shared::draft::form;

fn field(name: &str, kind: &str, required: bool) -> FieldInfo {
    FieldInfo {
        field: name.into(),
        kind: kind.into(),
        required,
        ..FieldInfo::default()
    }
}

fn articles() -> CollectionInfo {
    CollectionInfo {
        name: "articles".into(),
        fields: vec![
            field("title", "string", true),
            field("slug", "string", false),
            field("views", "integer", false),
            field("meta", "json", false),
            field("featured", "boolean", true),
        ],
        ..CollectionInfo::default()
    }
}

fn refused(fields: &[(&str, &str, &str)], message: &str) -> Refused {
    Refused {
        code: "VALIDATION_FAILED".into(),
        message: message.into(),
        fields: fields
            .iter()
            .map(|(f, r, m)| FieldProblem {
                field: f.to_string(),
                reason: r.to_string(),
                message: m.to_string(),
            })
            .collect(),
        ..Refused::default()
    }
}

#[test]
fn an_empty_required_value_is_said_at_its_field_by_its_label_before_anything_is_sent() {
    let found = before_sending(
        &articles(),
        &form(&[("title", "  "), ("slug", "a")]),
        |_| true,
    );
    assert_eq!(
        found.get("title").map(String::as_str),
        Some("Title is required")
    );
    assert_eq!(found.len(), 1, "{found:?}");
    let fine = before_sending(
        &articles(),
        &form(&[("title", "A"), ("featured", "false")]),
        |_| true,
    );
    assert!(fine.is_empty(), "{fine:?}");
}

#[test]
fn a_value_that_is_not_of_the_kind_of_its_field_is_said_at_the_field() {
    let found = before_sending(
        &articles(),
        &form(&[("title", "A"), ("views", "many"), ("meta", "{not json")]),
        |_| true,
    );
    let mut fields: Vec<&str> = found.keys().map(String::as_str).collect();
    fields.sort();
    assert_eq!(fields, ["meta", "views"]);
    assert!(found["views"].contains("Views"), "{found:?}");
    // The key of a collection whose keys the person gives (issue #509) is checked by its rule, in plain words.
    let pages = CollectionInfo {
        id_type: "text".into(),
        ..articles()
    };
    let key = |text: &str| {
        before_sending(&pages, &form(&[("title", "A"), ("id", text)]), |_| true)
            .get("id")
            .cloned()
    };
    assert_eq!(key(""), Some("ID is required".to_string()));
    let bad = key("about us").unwrap_or_default();
    assert!(
        bad.starts_with("ID has to be") && !bad.contains("\"id\""),
        "{bad}"
    );
    assert_eq!(key("about-us"), None);
    assert_eq!(
        before_sending(&articles(), &form(&[("title", "A"), ("id", "")]), |_| true).get("id"),
        None,
        "a key Headla makes is not checked"
    );
}

// The closest test is `a_value_that_is_not_of_the_kind_of_its_field_is_said_at_the_field`; every value there was typed, and here one was
// in the item before.
#[test]
fn a_value_the_item_already_held_is_not_judged_by_the_control() {
    let level = FieldInfo {
        control: "slider".into(),
        control_options: serde_json::json!({"step": 5.0}),
        ..field("level", "integer", false)
    };
    let info = CollectionInfo {
        fields: vec![field("title", "string", true), level],
        ..articles()
    };
    let old = form(&[("title", "A"), ("level", "42")]);
    let found = |touched: &str| before_sending(&info, &old, |f| f == touched);
    assert!(found("title").is_empty(), "42 was there before");
    assert!(
        found("level")["level"].contains("in steps of 5"),
        "42 was typed"
    );
    let broken = form(&[("title", "A"), ("level", "many")]);
    assert!(before_sending(&info, &broken, |_| false).contains_key("level"));
}

#[test]
fn the_reasons_of_a_refused_save_are_said_in_the_words_of_the_label() {
    let r = refused(
        &[
            (
                "title",
                "REQUIRED",
                "Value for field \"title\" can't be null.",
            ),
            ("slug", "DUPLICATE_VALUE", "has to be unique"),
            (
                "views",
                "INVALID_VALUE",
                "Value for field \"views\" must be a whole number.",
            ),
        ],
        "3 fields are not valid.",
    );
    let (found, banner) = from_refused(&articles(), &r);
    assert_eq!(found["title"], "Title is required");
    assert_eq!(found["slug"], "This slug is already used");
    assert_eq!(
        found["views"],
        "Value for field \"views\" must be a whole number."
    );
    assert_eq!(banner, None, "every problem is at a field");
}

#[test]
fn a_failure_that_belongs_to_no_field_stays_a_banner() {
    let (none, banner) = from_refused(
        &articles(),
        &Refused::plain("The database can't be reached."),
    );
    assert!(none.is_empty());
    assert_eq!(banner.as_deref(), Some("The database can't be reached."));
    // A field the form does not have keeps the banner too, besides the fields it does have.
    let r = refused(
        &[("title", "REQUIRED", ""), ("ghost", "INVALID_VALUE", "x")],
        "2 fields are not valid.",
    );
    let (found, banner) = from_refused(&articles(), &r);
    assert_eq!(found.len(), 1);
    assert_eq!(banner.as_deref(), Some("2 fields are not valid."));
}

#[test]
fn the_first_problem_is_the_first_field_of_the_form_not_the_first_the_server_named() {
    let mut p = Problems::new();
    p.insert("views".into(), "x".into());
    p.insert("slug".into(), "y".into());
    assert_eq!(first(&articles(), &p).as_deref(), Some("slug"));
    assert_eq!(first(&articles(), &Problems::new()), None);
}
