//! The rules of indexes: names, which fields may be indexed, and what a new index is refused for.

use super::*;
use crate::model::FieldType;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn posts() -> Collection {
    let mut slug = Field::new("slug", FieldType::String);
    slug.unique = true;
    Collection {
        collection: "posts".into(),
        fields: vec![
            Field::primary_key(),
            Field::new("status", FieldType::String),
            Field::new("views", FieldType::Integer),
            Field::new("body", FieldType::Text),
            Field::new("meta", FieldType::Json),
            Field::new("tags", FieldType::M2m),
            slug,
        ],
        ..Default::default()
    }
}

#[test]
fn a_name_is_short_enough_for_the_database_and_never_the_same_for_other_fields() {
    let a = index_name("posts", &names(&["status", "views"]));
    assert!(a.starts_with("posts_status_views_"), "{a}");
    assert_eq!(
        a,
        index_name("posts", &names(&["status", "views"])),
        "the same every time"
    );
    assert_ne!(
        a,
        index_name("posts", &names(&["views", "status"])),
        "order matters"
    );
    assert_ne!(
        index_name("a_b", &names(&["c"])),
        index_name("a", &names(&["b_c"])),
        "words that read alike"
    );
    let long = index_name(&"t".repeat(63), &names(&[&"f".repeat(63)]));
    assert!(long.len() <= 63, "{} characters", long.len());
}

#[test]
fn a_field_with_a_column_and_a_comparable_type_may_be_indexed() {
    let c = posts();
    for ok in ["status", "views"] {
        assert_eq!(can_index(c.field(ok).unwrap()), Ok(()), "{ok}");
    }
    for (name, said) in [
        ("id", "indexed already"),
        ("body", "too large"),
        ("meta", "compared whole"),
        ("tags", "no column"),
    ] {
        let why = can_index(c.field(name).unwrap()).unwrap_err();
        assert!(why.contains(said), "{name}: {why}");
    }
}

#[test]
fn the_index_option_is_refused_on_a_unique_field_and_on_one_that_cannot_be_indexed() {
    let c = posts();
    let mut f = c.field("status").unwrap().clone();
    assert!(check_flag(&f).is_ok(), "no index asked for");
    f.index = true;
    assert!(check_flag(&f).is_ok());
    let mut unique = c.field("slug").unwrap().clone();
    unique.index = true;
    assert!(check_flag(&unique).is_err());
    let mut body = c.field("body").unwrap().clone();
    body.index = true;
    assert!(check_flag(&body).is_err());
}

#[test]
fn an_index_on_several_fields_needs_two_to_eight_fields_that_exist_once_each() {
    let c = posts();
    assert!(check_new(&c, &names(&["status", "views"])).is_ok());
    for (fields, said) in [
        (names(&["status"]), "at least two"),
        (names(&["status", "status"]), "twice"),
        (names(&["status", "nope"]), "doesn't exist"),
        (names(&["status", "body"]), "body"),
        (names(&["a"; 9]), "at most 8"),
    ] {
        let why = check_new(&c, &fields).unwrap_err().to_string();
        assert!(why.contains(said), "{fields:?}: {why}");
    }
}

#[test]
fn the_same_fields_in_the_same_order_are_refused_twice_and_in_another_order_are_not() {
    let mut c = posts();
    c.indexes.push(Index {
        name: "posts_status_views_x".into(),
        fields: names(&["status", "views"]),
        unique: false,
    });
    assert!(matches!(
        check_new(&c, &names(&["status", "views"])),
        Err(ApiError::Conflict(_))
    ));
    assert!(check_new(&c, &names(&["views", "status"])).is_ok());
    assert!(find(&c, "posts_status_views_x").is_ok());
    assert!(find(&c, "other").is_err());
}
