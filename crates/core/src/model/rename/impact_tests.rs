//! What a rename touches, and the filters it rewrites (issue #2).

use super::fixture_tests::*;
use super::*;
use crate::access::{Grant, Role, RowPolicy};
use serde_json::json;

#[test]
fn what_a_rename_touches_is_listed_in_words() {
    let s = snap();
    let i = impact(&s, &collection_change("articles", "posts"));
    assert!(
        i.relations
            .contains(&"comments.article points at articles".to_string()),
        "{:?}",
        i.relations
    );
    assert!(i
        .relations
        .contains(&"articles.author points at people".to_string()));
    assert_eq!(i.grants, ["editor: select, update"]);
    assert_eq!(
        i.row_policies.len(),
        2,
        "the policies on the collection: {:?}",
        i.row_policies
    );
    assert!(i.other[0].contains("/items/articles"));
    let f = impact(&s, &field_change("articles", "title", "headline"));
    assert_eq!(f.column_grants, ["editor: select lists the column"]);
    assert_eq!(
        f.row_policies.len(),
        3,
        "the policies whose condition names the field: {:?}",
        f.row_policies
    );
    assert!(f.other.iter().any(|l| l.contains("title of its items")));
    let link = impact(&s, &field_change("comments", "article", "post"));
    assert!(
        link.relations
            .iter()
            .any(|l| l.starts_with("articles.comments") && l.contains("through comments.article")),
        "{:?}",
        link.relations
    );
}

/// Issue #1182. Closest test: `what_a_rename_touches_is_listed_in_words` above, which is near 50 lines; a policy in its project would
/// change the lists it expects.
#[test]
fn a_grant_of_an_access_policy_is_listed_by_the_name_of_the_policy() {
    let mut s = snap();
    let named = |id: &str, name: &str| crate::access::AccessPolicy {
        id: id.into(),
        name: name.into(),
        description: String::new(),
    };
    s.policies = vec![named("p1", "Reviewing"), named("p2", "Archiving")];
    s.grants = vec![
        Grant::whole("p2", "articles", "select", "allow"),
        Grant::whole("gone", "articles", "select", "allow"),
    ];
    s.row_policies = vec![RowPolicy {
        id: 1,
        role_id: "p1".into(),
        collection: "articles".into(),
        privilege: "select".into(),
        name: "drafts".into(),
        using_expr: None,
        check_expr: None,
    }];
    let i = impact(&s, &collection_change("articles", "posts"));
    assert_eq!(i.grants, ["Archiving: select", "gone: select"]);
    assert_eq!(
        i.row_policies,
        ["Reviewing: \"drafts\" on articles (select)"]
    );
    // A role is a holder too, by its id or its key.
    s.roles = vec![Role::administrator("r1")];
    for reference in ["r1", "administrator"] {
        let held = s.holder(reference).map(|h| (h.id, h.name));
        assert_eq!(held, Some(("r1", "Administrator")), "{reference}");
    }
    assert_eq!(s.holder("Archiving"), None, "a policy has no key");
}

#[test]
fn a_filter_keeps_the_operators_the_values_and_the_other_collections_keys() {
    let s = snap();
    let f = json!({"_or": [{"title": {"_eq": "title"}}, {"people": 1}], "author": {"title": {"_eq": 1}}});
    let out = rename_in_filter(&s, "articles", &f, ("articles", "title", "headline"));
    assert_eq!(
        out,
        json!({"_or": [{"headline": {"_eq": "title"}}, {"people": 1}], "author": {"title": {"_eq": 1}}}),
        "people.title is another field"
    );
    assert_eq!(
        rename_in_filter(
            &s,
            "articles",
            &json!("not an object"),
            ("articles", "title", "x")
        ),
        json!("not an object")
    );
}

/// Closest existing test: `what_a_rename_touches_is_listed_in_words`. It cannot take a named role: that test's snapshot has no roles,
/// so the ids are shown; this one adds the role of the grant, which the people who read the sentence know by its name (issue #282).
#[test]
fn a_role_is_named_by_its_name_and_not_by_its_id_in_the_sentences() {
    let mut s = snap();
    s.roles.push(Role {
        id: "0190a4f2-7c1e-7b3a-9d2f-5e6a7b8c9d0e".into(),
        key: Some("editor".into()),
        name: "Editor".into(),
        is_superuser: false,
        ..Role::administrator("")
    });
    s.grants[0].role_id = "0190a4f2-7c1e-7b3a-9d2f-5e6a7b8c9d0e".into();
    let f = impact(&s, &field_change("articles", "title", "headline"));
    assert_eq!(f.column_grants, ["Editor: select lists the column"]);
    assert!(
        f.row_policies.iter().all(|p| !p.contains("0190a4f2")),
        "{:?}",
        f.row_policies
    );
}

// The closest tests are `renaming_a_field_follows_grants_title_relations_and_row_policies` (`check_tests.rs`, a file of 300 lines) and
// `what_a_rename_touches_is_listed_in_words` above, whose grants have no presets.
#[test]
fn the_presets_of_a_grant_follow_a_renamed_field_and_are_listed() {
    let mut s = snap();
    let presets = json!({"title": "New", "author": 1});
    s.grants[1].presets = presets.as_object().cloned();
    let title = field_change("articles", "title", "headline");
    let after = apply(&s, &title, None, 0);
    let now = after.grants[1]
        .presets
        .clone()
        .map(serde_json::Value::Object);
    assert_eq!(now, Some(json!({"headline": "New", "author": 1})));
    let other = apply(&s, &field_change("people", "name", "title"), None, 0);
    assert_eq!(other.grants[1].presets, s.grants[1].presets);
    assert_eq!(
        impact(&s, &title).column_grants,
        [
            "editor: select lists the column",
            "editor: update fills the field in"
        ]
    );
    let name = impact(&s, &field_change("people", "name", "title"));
    assert_eq!(name.column_grants, Vec::<String>::new());
}

/// Issue #1857. Closest test: `what_a_rename_touches_is_listed_in_words` above, about what a person reads; nothing else looks at the model
/// after a rename of a collection with an index on several fields.
#[test]
fn the_indexes_of_a_renamed_key_get_the_names_their_new_keys_give() {
    use crate::model::index::index_name;
    use crate::model::Index;
    let index = |coll: &str, fields: [&str; 2]| {
        let fields = fields.map(String::from).to_vec();
        Index {
            name: index_name(coll, &fields),
            fields,
            unique: false,
        }
    };
    let mut s = snap();
    for c in &mut s.collections {
        let own = index(&c.collection, ["title", "author"]);
        c.indexes = vec![own];
    }
    let of = |s: &Snapshot, coll: &str| s.collection(coll).map(|c| c.indexes.clone());
    let renamed = apply(&s, &collection_change("articles", "posts"), None, 0);
    let expected = vec![index("posts", ["title", "author"])];
    assert_eq!(of(&renamed, "posts"), Some(expected));
    let field = apply(&s, &field_change("articles", "title", "headline"), None, 0);
    let expected = vec![index("articles", ["headline", "author"])];
    assert_eq!(of(&field, "articles"), Some(expected));
    for after in [&renamed, &field] {
        assert_eq!(of(after, "people"), of(&s, "people"), "not renamed");
    }
}
