//! The alias a recipe may add (issue #217): a one-to-many or many-to-many field on the collection the relation starts at,
//! which has no column and reads the other side, wired to the field or the junction the recipe makes.

use super::fixture_tests::{on_blog as plan, with_alias as request};
use super::*;
use crate::model::{Field, FieldType};

fn alias_of(p: &Plan) -> Option<(String, Field)> {
    p.steps.iter().rev().find_map(|s| match s {
        Step::AddField {
            collection, field, ..
        } if !field.has_column() => Some((collection.clone(), (**field).clone())),
        _ => None,
    })
}

#[test]
fn a_many_to_many_with_an_alias_adds_the_field_to_the_collection_wired_to_the_junction() {
    let p = plan("m2m", &request("posts", "tags", None, Some("tags"))).unwrap();
    assert_eq!(p.steps.len(), 2);
    assert_eq!(p.collections(), ["posts_tags", "posts"]);
    let (owner, f) = alias_of(&p).unwrap();
    assert_eq!(
        (owner.as_str(), f.field.as_str(), f.field_type),
        ("posts", "tags", FieldType::M2m)
    );
    assert_eq!(f.related_collection.as_deref(), Some("tags"));
    assert_eq!(f.junction_collection.as_deref(), Some("posts_tags"));
    assert_eq!(
        (f.junction_field.as_deref(), f.related_field.as_deref()),
        (Some("posts_id"), Some("tags_id"))
    );
}

#[test]
fn a_one_to_many_with_an_alias_adds_the_field_to_the_one_side_wired_to_the_field_that_points_back()
{
    let p = plan(
        "o2m",
        &request("posts", "comments", Some("post"), Some("comments")),
    )
    .unwrap();
    assert_eq!(p.steps.len(), 2);
    let (owner, f) = alias_of(&p).unwrap();
    assert_eq!((owner.as_str(), f.field_type), ("posts", FieldType::O2m));
    assert_eq!(f.related_collection.as_deref(), Some("comments"));
    assert_eq!(f.related_field.as_deref(), Some("post"));
}

#[test]
fn without_an_alias_nothing_is_added_to_the_collection_that_starts_the_relation() {
    for (id, field) in [
        ("m2m", None),
        ("o2m", Some("post")),
        ("m2o", Some("main_tag")),
    ] {
        let p = plan(id, &request("posts", "tags", field, None)).unwrap();
        assert!(alias_of(&p).is_none(), "{id}");
    }
    let blank = request("posts", "tags", Some("main_tag"), Some(" "));
    assert!(plan("m2o", &blank).is_ok(), "a blank alias asks for none");
}

/// Issue #2033: the alias was dropped without a word. Closest test: `an_alias_that_clashes_or_is_not_a_name_plans_nothing`, whose kinds
/// make a list and refuse a bad name; it does not look at the answer, so it cannot be extended.
#[test]
fn a_many_to_one_refuses_an_alias_because_it_makes_no_list() {
    let asked = request("posts", "tags", Some("main_tag"), Some("posts"));
    let refused = plan("m2o", &asked).unwrap_err();
    assert_eq!(
        (refused.status(), refused.code()),
        (422, "PROPERTY_NOT_APPLICABLE")
    );
    let named: Vec<String> = refused
        .field_errors()
        .into_iter()
        .map(|e| e.field)
        .collect();
    assert_eq!(named, ["alias"]);
}

#[test]
fn an_alias_that_clashes_or_is_not_a_name_plans_nothing() {
    for (id, field, alias) in [
        ("m2m", None, "title"),
        ("m2m", None, "id"),
        ("m2m", None, "1bad"),
        ("o2m", Some("post"), "title"),
    ] {
        let r = plan(id, &request("posts", "comments", field, Some(alias)));
        assert!(r.is_err(), "{id} {alias}");
    }
    // A one-to-many of a collection to itself: the alias must not take the name of the field that points back.
    assert!(plan(
        "o2m",
        &request("posts", "posts", Some("parent"), Some("parent"))
    )
    .is_err());
    assert!(plan(
        "o2m",
        &request("posts", "posts", Some("parent"), Some("children"))
    )
    .is_ok());
}
