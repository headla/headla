//! The one-to-one recipe (issue #125): what it plans, and what it refuses before anything is planned.

use super::fixture_tests;
use super::o2o::convert;
use super::*;
use crate::model::relations::{self, DeleteRule};
use crate::model::FieldType;

fn snap() -> Snapshot {
    fixture_tests::snapshot(&["users", "profiles"])
}

fn request(field: Option<&str>, alias: Option<&str>) -> RelationRequest {
    fixture_tests::with_alias("profiles", "users", field, alias)
}

fn plan(req: &RelationRequest) -> ApiResult<Plan> {
    fixture_tests::plan("o2o", req, &snap())
}

#[test]
fn a_one_to_one_is_a_recipe_that_adds_the_key_field_to_the_collection_that_points() {
    assert!(shared().ids().any(|i| i == "o2o"));
    assert!(kind("o2o").is_some_and(|r| r.adds_field_to_owner()));
    let p = plan(&request(Some("user"), None)).unwrap();
    match &p.steps[..] {
        [Step::AddField {
            collection,
            field,
            sort,
        }] => {
            assert_eq!(
                (collection.as_str(), field.field.as_str(), *sort),
                ("profiles", "user", 2)
            );
            assert_eq!(field.field_type, FieldType::O2o);
            assert!(field.unique && !field.required && field.on_delete.is_none());
            assert_eq!(field.related_collection.as_deref(), Some("users"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_alias_adds_the_field_that_shows_the_item_to_the_other_collection() {
    let p = plan(&request(Some("user"), Some("profile"))).unwrap();
    assert_eq!(p.collections(), ["profiles", "users"]);
    match &p.steps[1] {
        Step::AddField {
            collection, field, ..
        } => {
            assert_eq!(
                (collection.as_str(), field.field.as_str()),
                ("users", "profile")
            );
            assert_eq!(field.field_type, FieldType::O2oInverse);
            assert_eq!(field.related_collection.as_deref(), Some("profiles"));
            assert_eq!(field.related_field.as_deref(), Some("user"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_rule_and_the_requirement_are_checked_together() {
    let with = |required: bool, rule: Option<&str>| {
        let mut r = request(Some("user"), None);
        r.required = required;
        r.on_delete = rule.map(String::from);
        plan(&r)
    };
    let rule = |p: ApiResult<Plan>| match p.unwrap().steps.remove(0) {
        Step::AddField { field, .. } => (field.required, field.on_delete),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        rule(with(true, Some("CASCADE"))),
        (true, Some(DeleteRule::Cascade))
    );
    assert_eq!(
        rule(with(false, Some("restrict"))),
        (false, Some(DeleteRule::Restrict))
    );
    assert_eq!(rule(with(false, None)), (false, None));
    assert!(
        with(true, None).is_err(),
        "required and set to empty can not both hold"
    );
    assert!(with(true, Some("SET NULL")).is_err());
    assert!(with(false, Some("explode")).is_err());
}

#[test]
fn a_name_that_clashes_or_a_collection_that_is_missing_plans_nothing() {
    for (req, why) in [
        (request(None, None), "no field name"),
        (request(Some("title"), None), "the key field clashes"),
        (request(Some("user"), Some("title")), "the alias clashes"),
        (request(Some("1bad"), None), "not a name"),
        (
            RelationRequest {
                junction_id_type: None,
                related: "ghosts".into(),
                ..request(Some("user"), None)
            },
            "no such collection",
        ),
    ] {
        assert!(plan(&req).is_err(), "{why}");
    }
    // A one-to-one of a collection to itself: the alias must not take the name of the key.
    let own = RelationRequest {
        junction_id_type: None,
        related: "profiles".into(),
        ..request(Some("partner"), Some("partner"))
    };
    assert!(plan(&own).is_err());
    let own = RelationRequest {
        junction_id_type: None,
        related: "profiles".into(),
        ..request(Some("partner"), Some("partner_of"))
    };
    assert!(plan(&own).is_ok());
}

fn with_author() -> Snapshot {
    let mut s = snap();
    let author = relations::kind("m2o")
        .map(|k| k.define("user", "users"))
        .unwrap();
    if let Some(c) = s
        .collections
        .iter_mut()
        .find(|c| c.collection == "profiles")
    {
        c.fields.push(author);
    }
    s
}

#[test]
fn a_many_to_one_field_becomes_a_one_to_one_and_may_get_the_field_on_the_other_side() {
    let p = convert(&with_author(), ("profiles", "user"), Some("profile")).unwrap();
    assert!(
        matches!(&p.steps[0], Step::OneToOne { collection, field } if collection == "profiles" && field == "user")
    );
    assert_eq!(
        (p.label(), p.collections()),
        (
            "profiles.user".to_string(),
            vec!["profiles".to_string(), "users".to_string()]
        )
    );
    match &p.steps[1] {
        Step::AddField {
            collection, field, ..
        } => {
            assert_eq!(
                (
                    collection.as_str(),
                    field.field.as_str(),
                    field.related_field.as_deref()
                ),
                ("users", "profile", Some("user"))
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        convert(&with_author(), ("profiles", "user"), None)
            .unwrap()
            .steps
            .len(),
        1
    );
}

#[test]
fn only_a_many_to_one_field_can_be_converted() {
    let s = with_author();
    for (coll, field) in [
        ("profiles", "title"),
        ("profiles", "ghost"),
        ("ghosts", "user"),
        ("profiles", "id"),
    ] {
        assert!(convert(&s, (coll, field), None).is_err(), "{coll}.{field}");
    }
    assert!(convert(&s, ("profiles", "user"), Some("bio")).is_ok());
    assert!(
        convert(&s, ("profiles", "user"), Some("title")).is_err(),
        "users already has a title"
    );
}
