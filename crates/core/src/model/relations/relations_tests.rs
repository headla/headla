//! Tests of the relation kind registry: the kinds, what a field of a kind is, and how a written value is read.

use super::*;
use crate::model::FieldType;
use serde_json::json;

#[test]
fn the_kinds_are_listed_and_the_stored_type_of_each_is_the_relation_type() {
    assert_eq!(
        shared().ids().collect::<Vec<_>>(),
        ["m2o", "o2m", "m2m", "o2o", "o2o-inverse"]
    );
    assert!(shared().duplicate_ids().is_empty());
    for k in shared().all() {
        let f = k.define("author", "authors");
        assert_eq!(f.field_type.spec().id(), k.id());
        assert!(f.field_type.is_relation());
        assert_eq!(of(&f).map(|x| x.id()), Some(k.id()));
        assert_eq!(f.related_collection.as_deref(), Some("authors"));
    }
    assert!(kind("o2x").is_none());
}

#[test]
fn a_field_that_is_not_a_relation_has_no_kind() {
    let plain = Field::new("title", FieldType::String);
    assert!(of(&plain).is_none());
    assert!(Relation::of("articles", &plain).is_none());
    let rel = Relation::of("articles", &shared().all()[0].define("author", "authors"));
    assert_eq!(
        rel,
        Some(Relation {
            collection: "articles".into(),
            field: "author".into(),
            related_collection: "authors".into(),
        })
    );
}

#[test]
fn many_to_one_holds_one_target_that_is_written_before_the_item_and_unset_on_delete() {
    let k = kind("m2o").unwrap();
    assert_eq!(k.shape(), Shape::One);
    assert_eq!(k.phase(), Phase::BeforeParent);
    assert_eq!(k.delete_rule().label(), "set to empty");
    assert_eq!(
        (k.default_control(), k.default_format()),
        ("relation", "related-item-title")
    );
}

#[test]
fn a_key_links_a_null_unlinks_and_an_object_is_left_to_the_value_check() {
    let k = kind("m2o").unwrap();
    let linked = k.parse_nested(&json!(7)).unwrap();
    assert_eq!(linked.link, vec![json!(7)]);
    assert!(linked.unlink.is_empty() && linked.create.is_empty() && linked.update.is_empty());
    let unlinked = k.parse_nested(&json!(null)).unwrap();
    assert_eq!(unlinked.unlink, vec![json!(null)]);
    assert_eq!(
        k.parse_nested(&json!({"name": "x"})).unwrap(),
        Nested::default()
    );
}

#[test]
fn every_kind_has_its_default_control_and_format_in_the_registries() {
    use crate::presentation::{controls, formats};
    for k in shared().all() {
        assert!(
            controls::shared().get(k.default_control()).is_some(),
            "{}",
            k.id()
        );
        assert!(
            formats::shared().get(k.default_format()).is_some(),
            "{}",
            k.id()
        );
    }
}

fn author() -> Field {
    kind("m2o")
        .map(|k| k.define("author", "authors"))
        .unwrap_or_else(|| Field::new("author", FieldType::String))
}

#[test]
fn the_keys_of_a_batch_are_each_target_once_in_order() {
    let mut f = author();
    f.related_key = Some(crate::model::key_kinds::number::kind());
    let row =
        |v: Value| -> Item { serde_json::from_value(json!({"author": v})).unwrap_or_default() };
    let rows = [
        row(json!(3)),
        row(json!(1)),
        row(json!(3)),
        row(json!(null)),
        row(json!("x")),
    ];
    let keys = of(&f).map(|k| k.keys(&rows, &f));
    assert_eq!(keys, Some(vec![Key::Number(1), Key::Number(3)]));
    assert_eq!(of(&f).map(|k| k.keys(&[], &f)), Some(vec![]));
    // A link to a collection whose kind of key is known keeps only keys of that kind; one whose kind is not known (a collection
    // outside the snapshot, such as the users) keeps every key it holds, as before ID types: its keys are never taken for numbers.
    let u = "0190c0de-0000-7000-8000-000000000001";
    let rows = [row(json!(u)), row(json!(2))];
    let uuid = Key::read(u);
    let mut known = f.clone();
    known.related_key = Some(crate::model::key_kinds::uuid::kind());
    assert_eq!(
        of(&known).map(|k| k.keys(&rows, &known)),
        Some(uuid.into_iter().collect())
    );
    let mut unknown = f.clone();
    unknown.related_key = None;
    let all: Vec<Key> = [Some(Key::from(2)), uuid].into_iter().flatten().collect();
    assert_eq!(of(&unknown).map(|k| k.keys(&rows, &unknown)), Some(all));
}

#[test]
fn a_target_replaces_the_key_and_a_missing_one_gives_null() {
    let f = author();
    let found = HashMap::from([(Key::Number(3), json!({"name": "Mara"}))]);
    let attach = |raw: Value| of(&f).map(|k| k.attach(&raw, &found));
    assert_eq!(attach(json!(3)), Some(json!({"name": "Mara"})));
    assert_eq!(attach(json!(4)), Some(json!(null)));
    assert_eq!(attach(json!(null)), Some(json!(null)));
}

/// A one-to-many field of `posts` that shows the `comments` whose `post` holds the key of the post.
fn comments() -> Field {
    let mut f = kind("o2m")
        .map(|k| k.define("comments", "comments"))
        .unwrap_or_else(|| Field::new("c", FieldType::O2m));
    f.related_field = Some("post".into());
    f
}

/// A many-to-many field of `posts` that shows `tags` through the junction `posts_tags`.
fn tags() -> Field {
    let mut f = kind("m2m")
        .map(|k| k.define("tags", "tags"))
        .unwrap_or_else(|| Field::new("t", FieldType::M2m));
    f.junction_collection = Some("posts_tags".into());
    f.junction_field = Some("posts_id".into());
    f.related_field = Some("tags_id".into());
    f
}

#[test]
fn the_kinds_that_hold_many_have_no_column_and_are_written_after_the_item() {
    for id in ["o2m", "m2m"] {
        let k = kind(id).unwrap();
        assert_eq!(k.shape(), Shape::Many, "{id}");
        assert_eq!(k.phase(), Phase::AfterParent, "{id}");
        assert!(!k.define("x", "y").has_column(), "{id}");
        assert_eq!(k.delete_rule(), DeleteRule::SetNull, "{id}");
    }
    assert_eq!(
        kind("o2m").map(|k| k.default_control()),
        Some("list-picker")
    );
    assert_eq!(kind("m2m").map(|k| k.default_control()), Some("tag-picker"));
}

#[test]
fn the_link_rows_of_a_field_are_the_children_or_the_junction_and_the_row_holds_no_key() {
    let (c, t) = (comments(), tags());
    assert_eq!(
        of(&c).and_then(|k| k.link(&c)),
        Some(Link {
            collection: "comments".into(),
            owner: "post".into(),
            target: "id".into(),
            direct: true
        })
    );
    assert_eq!(
        of(&t).and_then(|k| k.link(&t)),
        Some(Link {
            collection: "posts_tags".into(),
            owner: "posts_id".into(),
            target: "tags_id".into(),
            direct: false
        })
    );
    assert_eq!(kind("m2o").and_then(|k| k.link(&author())), None);
    let row: Item = serde_json::from_value(json!({"id": 1})).unwrap_or_default();
    assert!(of(&c)
        .map(|k| k.keys(&[row], &c))
        .unwrap_or_default()
        .is_empty());
}

#[test]
fn a_field_that_is_not_wired_has_no_link_rows() {
    let bare = kind("m2m").map(|k| k.define("tags", "tags")).unwrap();
    assert_eq!(of(&bare).and_then(|k| k.link(&bare)), None);
    let bare = kind("o2m").map(|k| k.define("c", "comments")).unwrap();
    assert_eq!(of(&bare).and_then(|k| k.link(&bare)), None);
}

#[test]
fn a_list_names_the_whole_set_and_the_kinds_say_the_same_for_it() {
    for f in [comments(), tags()] {
        let n = of(&f)
            .map(|k| k.parse_nested(&json!([1, {"title": "x"}])))
            .unwrap()
            .unwrap();
        assert!(n.replace);
        assert_eq!((n.link, n.create.len()), (vec![json!(1)], 1));
        assert!(of(&f).map(|k| k.parse_nested(&json!(5))).unwrap().is_err());
    }
}

#[test]
fn found_targets_are_attached_as_a_list_of_the_keys_read() {
    let found = HashMap::from([
        (Key::Number(2), json!({"name": "b"})),
        (Key::Number(5), json!({"name": "e"})),
    ]);
    for f in [comments(), tags()] {
        let k = of(&f).unwrap();
        assert_eq!(
            k.attach(&json!([5, 9, 2]), &found),
            json!([{"name": "e"}, {"name": "b"}])
        );
        assert_eq!(k.attach(&json!([]), &found), json!([]));
    }
}
