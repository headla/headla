//! Renaming a key (issue #2): what a key may be and what follows a rename.

use super::fixture_tests::*;
use super::*;
use crate::model::{check_collection_name, check_new_field, Field, FieldType};
use serde_json::json;

#[test]
fn a_key_that_is_not_a_name_is_taken_or_is_the_same_is_refused_with_what_is_wrong() {
    let s = snap();
    for (change, ok) in [
        (collection_change("articles", "posts"), true),
        (collection_change("articles", "articles"), false),
        (collection_change("articles", "people"), false),
        (collection_change("articles", "Posts"), false),
        (collection_change("articles", "users"), false),
        (collection_change("articles", "headla_x"), false),
        (collection_change("ghosts", "x"), false),
        (field_change("articles", "title", "headline"), true),
        (field_change("articles", "title", "author"), false),
        (field_change("articles", "title", "1st"), false),
        (field_change("articles", "title", "title"), false),
        (field_change("articles", "id", "key"), false),
        (field_change("articles", "ghost", "x"), false),
        (field_change("ghosts", "title", "x"), false),
    ] {
        assert_eq!(check(&s, &change, 0).is_ok(), ok, "{change:?}");
    }
}

#[test]
fn an_old_key_that_still_works_is_not_free_for_another_collection_or_field() {
    let mut s = snap();
    s.aliases.push(KeyAlias {
        kind: AliasKind::Collection,
        collection: String::new(),
        old_key: "posts".into(),
        new_key: "articles".into(),
        expires: 100,
        created: 0,
    });
    s.aliases.push(KeyAlias {
        kind: AliasKind::Field,
        collection: "people".into(),
        old_key: "fullname".into(),
        new_key: "name".into(),
        expires: 100,
        created: 0,
    });
    assert!(
        matches!(check(&s, &collection_change("people", "posts"), 50), Err(ApiError::NotUnique(m)) if m.contains("old key"))
    );
    assert!(
        check(&s, &collection_change("people", "posts"), 100).is_ok(),
        "free once the period is over"
    );
    assert!(check(&s, &field_change("people", "id", "fullname"), 50).is_err());
    assert!(
        check(&s, &field_change("articles", "title", "fullname"), 50).is_ok(),
        "an old key belongs to its own collection"
    );
}

#[test]
fn taking_an_old_key_back_is_allowed_and_ends_its_alias() {
    let s = snap();
    let renamed = apply(&s, &collection_change("articles", "posts"), Some(100), 0);
    assert_eq!(
        check(&renamed, &collection_change("posts", "articles"), 50),
        Ok(())
    );
    let back = apply(
        &renamed,
        &collection_change("posts", "articles"),
        Some(100),
        0,
    );
    let old: Vec<&str> = back.aliases.iter().map(|a| a.old_key.as_str()).collect();
    assert_eq!(
        old,
        vec!["posts"],
        "the key taken back no longer stands for anything"
    );
    let fields = apply(
        &s,
        &field_change("articles", "title", "headline"),
        Some(100),
        0,
    );
    assert!(check(&fields, &field_change("articles", "headline", "title"), 50).is_ok());
    let back = apply(
        &fields,
        &field_change("articles", "headline", "title"),
        None,
        0,
    );
    assert!(back.aliases.is_empty());
    // A new collection or field can not take a key an old key still works for.
    assert!(check_collection_name(&renamed, "articles").is_err());
    assert!(check_collection_name(&renamed, "pages").is_ok());
    let extra = Field::new("title", FieldType::String);
    let articles = fields
        .collection("articles")
        .map(|c| c.fields.clone())
        .unwrap_or_default();
    assert!(check_new_field(&fields, "articles", &articles, &extra).is_err());
    assert!(check_new_field(&fields, "people", &[], &extra).is_ok());
}

#[test]
fn renaming_a_collection_moves_every_reference_to_it() {
    let s = snap();
    let after = apply(&s, &collection_change("articles", "posts"), Some(777), 1234);
    let names: Vec<&str> = after
        .collections
        .iter()
        .map(|c| c.collection.as_str())
        .collect();
    assert_eq!(
        names,
        ["posts", "people", "comments", "articles_tags", "tags"]
    );
    let article = after
        .collection("comments")
        .and_then(|c| c.field("article"))
        .unwrap();
    assert_eq!(article.related_collection.as_deref(), Some("posts"));
    let junction = after
        .collection("articles_tags")
        .and_then(|c| c.field("articles_id"))
        .unwrap();
    assert_eq!(junction.related_collection.as_deref(), Some("posts"));
    assert!(
        after
            .grants
            .iter()
            .filter(|g| g.collection == "posts")
            .count()
            == 2
    );
    assert!(after.grants.iter().all(|g| g.collection != "articles"));
    assert!(
        after
            .row_policies
            .iter()
            .filter(|p| p.collection == "posts")
            .count()
            == 2
    );
    assert_eq!(after.aliases.len(), 1);
    assert_eq!(
        (
            after.aliases[0].old_key.as_str(),
            after.aliases[0].new_key.as_str(),
            after.aliases[0].expires,
            after.aliases[0].created
        ),
        ("articles", "posts", 777, 1234),
        "the alias is made at the time the rename is made (issue #739)"
    );
    // A collection that is a junction: the field that names it moves too.
    let tags = apply(&s, &collection_change("articles_tags", "links"), None, 0);
    let field = tags
        .collection("articles")
        .and_then(|c| c.field("tags"))
        .unwrap();
    assert_eq!(field.junction_collection.as_deref(), Some("links"));
}

#[test]
fn renaming_a_collection_a_second_time_points_the_first_old_key_at_the_newest() {
    let first = apply(
        &snap(),
        &collection_change("articles", "posts"),
        Some(500),
        0,
    );
    let second = apply(&first, &collection_change("posts", "stories"), Some(900), 0);
    let old: Vec<(&str, &str)> = second
        .aliases
        .iter()
        .map(|a| (a.old_key.as_str(), a.new_key.as_str()))
        .collect();
    assert_eq!(old, [("articles", "stories"), ("posts", "stories")]);
    let fields = apply(
        &snap(),
        &field_change("articles", "title", "headline"),
        Some(500),
        0,
    );
    let moved = apply(&fields, &collection_change("articles", "posts"), None, 0);
    assert_eq!(
        moved.aliases[0].collection, "posts",
        "the old key of a field moves with its collection"
    );
}

#[test]
fn renaming_a_field_follows_grants_title_relations_and_row_policies() {
    let s = snap();
    let after = apply(&s, &field_change("articles", "title", "headline"), None, 0);
    let c = after.collection("articles").unwrap();
    assert!(c.field("headline").is_some() && c.field("title").is_none());
    assert_eq!(c.title_field.as_deref(), Some("headline"));
    let select = after
        .grants
        .iter()
        .find(|g| g.collection == "articles" && g.privilege == "select")
        .unwrap();
    assert_eq!(
        select.columns,
        Some(vec!["headline".to_string(), "author".to_string()])
    );
    let by_id = |id: i64| {
        after
            .row_policies
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.using_expr.clone())
            .unwrap()
    };
    assert_eq!(
        by_id(1),
        json!({"_and": [{"headline": {"_contains": "a"}}, {"author": {"name": {"_eq": "title"}}}]}),
        "the value \"title\" stays"
    );
    assert_eq!(
        by_id(2),
        json!({"article": {"headline": {"_eq": "x"}}, "text": {"_neq": "title"}}),
        "through a relation, in another collection's policy"
    );
    assert_eq!(by_id(3), json!({"name": {"_eq": "Ada"}}));
    assert_eq!(
        by_id(4),
        json!({"year(headline)": {"_eq": 2026}}),
        "a function of the field"
    );
    let changed: Vec<i64> = policies_changed(&s, &after).iter().map(|p| p.id).collect();
    assert_eq!(changed, [1, 2, 4]);
}

#[test]
fn renaming_the_field_a_link_goes_through_updates_the_fields_that_read_it() {
    let s = snap();
    let back = apply(&s, &field_change("comments", "article", "post"), None, 0);
    let comments = back
        .collection("articles")
        .and_then(|c| c.field("comments"))
        .unwrap();
    assert_eq!(
        comments.related_field.as_deref(),
        Some("post"),
        "a one-to-many reads the field that points back"
    );
    let junction = apply(
        &s,
        &field_change("articles_tags", "articles_id", "owner"),
        None,
        0,
    );
    let tags = junction
        .collection("articles")
        .and_then(|c| c.field("tags"))
        .unwrap();
    assert_eq!(tags.junction_field.as_deref(), Some("owner"));
    assert_eq!(tags.related_field.as_deref(), Some("tags_id"));
    let other = apply(&s, &field_change("people", "name", "full_name"), None, 0);
    assert!(
        other
            .collection("tags")
            .and_then(|c| c.field("name"))
            .is_some(),
        "a field of the same name elsewhere stays"
    );
    assert_eq!(
        other
            .row_policies
            .iter()
            .find(|p| p.id == 1)
            .and_then(|p| p.using_expr.clone())
            .unwrap()["_and"][1],
        json!({"author": {"full_name": {"_eq": "title"}}}),
        "a policy of another collection that reaches it through a relation"
    );
}

#[test]
fn a_field_that_a_formula_or_rule_reads_is_not_renamed() {
    // The closest test is the first one of this file; it builds the project without formulas, so this one adds one.
    let mut s = snap();
    let mut total = Field::new("total", FieldType::Float);
    total.formula = Some("price * 2".into());
    let articles = &mut s.collections[0];
    articles.fields.push(Field::new("price", FieldType::Float));
    articles.fields.push(total);
    let said = check(&s, &field_change("articles", "price", "cost"), 0).err();
    let said = said.map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains("total") && said.contains("price"), "{said}");
    assert!(check(&s, &field_change("articles", "total", "sum"), 0).is_ok());
}
