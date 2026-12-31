//! The relation recipes (issue #4): what each way of relating two collections changes in the schema, checked against a small
//! schema: names are validated, nothing is planned when a part is wrong, and a many-to-many plans its junction collection.

use super::fixture_tests::{on_blog as plan, with_junction as request};
use super::*;
use crate::model::FieldType;

#[test]
fn the_ways_to_relate_are_the_recipes_of_the_registry() {
    assert_eq!(
        shared().ids().collect::<Vec<_>>(),
        ["m2o", "o2m", "m2m", "o2o"]
    );
    assert!(shared().duplicate_ids().is_empty());
    assert!(kind("m2o").is_some_and(|r| r.adds_field_to_owner()));
    assert!(kind("o2m").is_some_and(|r| !r.adds_field_to_owner()));
    assert!(kind("m2m").is_some_and(|r| !r.adds_field_to_owner()));
    assert!(kind("m2o").is_some_and(|r| !r.through_relations()));
    assert!(["o2m", "m2m", "o2o"]
        .iter()
        .all(|id| kind(id).is_some_and(|r| r.through_relations())));
    assert!(kind("x").is_none());
}

#[test]
fn many_to_one_adds_a_field_to_the_collection_that_points() {
    let p = plan("m2o", &request("posts", "tags", Some("main_tag"), None)).unwrap();
    assert_eq!(p.steps.len(), 1);
    match &p.steps[0] {
        Step::AddField {
            collection,
            field,
            sort,
        } => {
            assert_eq!(
                (collection.as_str(), field.field.as_str(), *sort),
                ("posts", "main_tag", 2)
            );
            assert_eq!(field.related_collection.as_deref(), Some("tags"));
            assert!(field.field_type.is_relation());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn one_to_many_adds_the_field_to_the_many_side_pointing_back() {
    // One post has many comments: `comments.post` points at `posts`.
    let p = plan("o2m", &request("posts", "comments", Some("post"), None)).unwrap();
    match &p.steps[..] {
        [Step::AddField {
            collection, field, ..
        }] => {
            assert_eq!(
                (collection.as_str(), field.field.as_str()),
                ("comments", "post")
            );
            assert_eq!(field.related_collection.as_deref(), Some("posts"));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn many_to_many_plans_a_junction_collection_with_two_links() {
    let p = plan("m2m", &request("posts", "tags", None, None)).unwrap();
    match &p.steps[..] {
        [Step::CreateCollection(c)] => {
            assert_eq!(c.collection, "posts_tags");
            let links: Vec<(&str, Option<&str>)> = c
                .fields
                .iter()
                .filter(|f| !f.is_pk())
                .map(|f| (f.field.as_str(), f.related_collection.as_deref()))
                .collect();
            assert_eq!(
                links,
                [
                    ("posts_id", Some("posts")),
                    ("tags_id", Some("tags")),
                    ("link_order", None)
                ]
            );
            // A junction is a collection like any other: random keys by default (issue #286). Its hidden `link_order`
            // keeps the order the links were made in, which random keys do not.
            assert_eq!(c.id_type, "uuid4");
            let order = c.fields.iter().find(|f| f.field == "link_order");
            assert!(
                order.is_some_and(|f| f.hidden && f.readonly && f.field_type == FieldType::Uuid)
            );
        }
        other => panic!("{other:?}"),
    }
    let named = plan("m2m", &request("posts", "tags", None, Some("post_tags"))).unwrap();
    assert!(matches!(&named.steps[..], [Step::CreateCollection(c)] if c.collection == "post_tags"));
}

#[test]
fn nothing_is_planned_when_a_part_is_wrong() {
    let bad = |id: &str, r: RelationRequest| plan(id, &r).is_err();
    // Unknown collections.
    assert!(bad("m2o", request("posts", "ghosts", Some("g"), None)));
    assert!(bad("o2m", request("ghosts", "comments", Some("g"), None)));
    assert!(bad("m2m", request("posts", "ghosts", None, None)));
    // A long name is repeated up to 64 characters (issue #1705).
    let long = request("posts", &"k".repeat(1_000_000), Some("g"), None);
    let refused = plan("m2o", &long).err().map(|e| e.to_string());
    let told = format!("Collection \"{}…\" does not exist.", "k".repeat(64));
    assert!(refused == Some(told), "not the short refusal");
    // Names: missing, badly written, taken.
    for blank in [None, Some(" ")] {
        let unnamed = plan("m2o", &request("posts", "tags", blank, None)).unwrap_err();
        assert_eq!(
            unnamed,
            ApiError::field("field", "Say what to call the field.")
        );
    }
    assert!(bad("m2o", request("posts", "tags", Some("Main Tag"), None)));
    assert!(bad("m2o", request("posts", "tags", Some("title"), None)));
    assert!(bad(
        "o2m",
        request("posts", "comments", Some("title"), None)
    ));
    assert!(bad("m2m", request("posts", "tags", None, Some("comments"))));
    assert!(bad("m2m", request("posts", "tags", None, Some("Bad Name"))));
    assert!(bad("m2m", request("posts", "tags", None, Some("users"))));
    // A many-to-many of a collection with itself would give the junction one name for two links.
    assert!(bad("m2m", request("posts", "posts", None, None)));
    // A junction makes a key for each link, so its keys can't be typed in by a person (issue #509).
    let typed = RelationRequest {
        junction_id_type: Some("text".into()),
        ..request("posts", "tags", None, None)
    };
    let refused = plan("m2m", &typed).err().map(|e| e.to_string());
    assert_eq!(
        refused.as_deref(),
        Some("A junction collection makes a key for each link, so its ID type can't be text.")
    );
    let ordered = RelationRequest {
        junction_id_type: Some("uuid7".into()),
        ..request("posts", "tags", None, None)
    };
    assert!(plan("m2m", &ordered).is_ok());
}

#[test]
fn the_sort_of_a_new_field_is_after_the_fields_the_collection_has() {
    let p = plan("o2m", &request("posts", "comments", Some("post"), None)).unwrap();
    assert!(matches!(&p.steps[..], [Step::AddField { sort: 2, .. }]));
}

/// The junction a many-to-many of `a` and `b` plans on `snap`: its key and the keys of its two links.
fn junction(a: &str, b: &str, snap: &Snapshot) -> ApiResult<(Collection, [String; 2])> {
    let planned = super::fixture_tests::plan("m2m", &request(a, b, None, None), snap)?;
    match planned.steps.into_iter().next() {
        Some(Step::CreateCollection(c)) => {
            let links = [c.fields[1].field.clone(), c.fields[2].field.clone()];
            Ok((c, links))
        }
        other => panic!("{other:?}"),
    }
}

// Closest test: `many_to_many_plans_a_junction_collection_with_two_links`, whose blog has short keys that no other link shares.
#[test]
fn the_keys_of_a_junction_always_fit_and_two_links_never_share_one() {
    // Keys of 63 characters that share the first 60 (issue #1857).
    let long = |end: &str| format!("{}{end}", "k".repeat(60));
    let (a, b, c) = (long("aaa"), long("bbb"), long("ccc"));
    let mut snap = super::fixture_tests::snapshot(&[&a, &b, &c, "a", "a_b", "b_c", "c"]);
    let (ab, links) = junction(&a, &b, &snap).unwrap();
    let (ac, _) = junction(&a, &c, &snap).unwrap();
    assert_ne!(ab.collection, ac.collection);
    assert_ne!(links[0], links[1]);
    for key in [&ab.collection, &ac.collection, &links[0], &links[1]] {
        assert!(crate::model::valid_identifier(key), "{key}");
    }
    assert_eq!(ab.indexes[0].fields, links);
    assert_eq!(
        junction(&a, &b, &snap).unwrap().0.collection,
        ab.collection,
        "the same every time"
    );
    // `a_b` with `c` and `a` with `b_c` read alike.
    let (first, _) = junction("a_b", "c", &snap).unwrap();
    assert_eq!(first.collection, "a_b_c");
    snap.collections.push(first);
    let (second, links) = junction("a", "b_c", &snap).unwrap();
    assert!(
        second.collection.starts_with("a_b_c_"),
        "{}",
        second.collection
    );
    assert_eq!(links, ["a_id", "b_c_id"]);
    // The same two collections a second time need a key of the person's own, and so does a key that a plain collection has.
    for (x, y) in [("a_b", "c"), ("c", "a_b")] {
        let again = junction(x, y, &snap).map(|(c, _)| c.collection);
        assert_eq!(again.is_err(), x == "a_b", "{again:?}");
    }
    snap.collections[7].indexes.clear();
    assert!(junction("a", "b_c", &snap).is_err());
}

// Closest test: the one above, in which no collection is renamed after it was linked.
#[test]
fn a_junction_that_kept_its_key_after_a_rename_leaves_it_to_no_other_link() {
    let long = |end: &str| format!("{}{end}", "k".repeat(60));
    for (a, b) in [("posts".into(), "tags".into()), (long("aaa"), long("bbb"))] {
        let mut snap = super::fixture_tests::snapshot(&[&a, &b, "renamed"]);
        let mut keys: Vec<String> = vec![];
        for round in 1..=4 {
            let (mut made, _) = junction(&a, &b, &snap).unwrap();
            assert!(crate::model::valid_identifier(&made.collection));
            assert!(!keys.contains(&made.collection), "{round}: {keys:?}");
            keys.push(made.collection.clone());
            // `a` gets another key, and a new collection the key `a`: the junction stands and links the renamed one.
            made.fields[1].related_collection = Some("renamed".into());
            snap.collections.push(made);
        }
    }
}

#[test]
fn a_key_that_just_fits_is_not_cut() {
    // `<key>_id` has 63 characters for a key of 60.
    let (fits, cut) = ("k".repeat(60), "k".repeat(61));
    let snap = super::fixture_tests::snapshot(&[&fits, &cut, "x"]);
    assert_eq!(
        junction(&fits, "x", &snap).unwrap().1[0],
        format!("{fits}_id")
    );
    let (c, links) = junction(&cut, "x", &snap).unwrap();
    assert_eq!(c.collection, format!("{cut}_x"));
    assert!(
        links[0].len() <= 63 && links[0] != format!("{cut}_id"),
        "{links:?}"
    );
}

// Closest test: `many_to_many_plans_a_junction_collection_with_two_links`, which plans a junction and changes nothing of it.
#[test]
fn the_pair_index_that_makes_a_junction_stays_while_the_order_of_its_links_does() {
    let snap = super::fixture_tests::snapshot(&["posts", "tags"]);
    let (mut c, links) = junction("posts", "tags", &snap).unwrap();
    let pair = c.indexes[0].clone();
    let named = |name: &str, unique| Index {
        name: name.into(),
        fields: vec![links[1].clone(), links[0].clone()],
        unique,
    };
    let drop = |c: &Collection, name: &str| super::m2m::check_pair_stays(c, name);
    c.indexes.push(named("plain", false));
    let said = "This index makes \"posts_tags\" a junction, so \"link_order\" keeps the order of its links. Delete \"link_order\" first.";
    assert_eq!(
        drop(&c, &pair.name),
        Err(ApiError::invalid_payload(said)),
        "a plain index on the same links does not make a junction"
    );
    assert_eq!(drop(&c, "plain"), Ok(()));
    // Another unique pair keeps it a junction; without the field there is no order to keep.
    c.indexes.push(named("second", true));
    assert_eq!(drop(&c, &pair.name), Ok(()));
    c.indexes.pop();
    c.fields.retain(|f| f.field != "link_order");
    assert_eq!(drop(&c, &pair.name), Ok(()));
}
