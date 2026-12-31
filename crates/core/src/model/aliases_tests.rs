//! Reading a request through the aliases of renamed keys (issue #2).

use super::*;
use crate::items::pairs;
use crate::model::Collection;
use crate::{Field, FieldType};
use serde_json::json;

pub(super) const NOW: i64 = 1_000;

/// The path, the query and the body of a request.
type Sent<'a> = (
    &'a str,
    Option<&'a [(String, String)]>,
    Option<&'a serde_json::Value>,
);

/// The request as a caller who may use everything has it read.
fn translate(snap: &Snapshot, (path, query, body): Sent<'_>, now: i64) -> Option<Translated> {
    super::translate(snap, ("PATCH", path, query, body), now, &|_, _, _| true)
}

/// A relation field of a collection, pointing at `to` (its current key).
fn rel(name: &str, kind: FieldType, to: &str) -> Field {
    let mut f = Field::new(name, kind);
    f.related_collection = Some(to.into());
    f
}

/// articles.author (many-to-one), articles.coauthors (many-to-many) and people.mentor (many-to-one) lead to people.
pub(super) fn snap() -> Snapshot {
    let c = |name: &str, fields: Vec<Field>| Collection {
        collection: name.into(),
        fields,
        ..Default::default()
    };
    Snapshot {
        collections: vec![
            c(
                "articles",
                vec![
                    rel("author", FieldType::M2o, "people"),
                    rel("coauthors", FieldType::M2m, "people"),
                ],
            ),
            c("people", vec![rel("mentor", FieldType::M2o, "people")]),
        ],
        aliases: vec![
            KeyAlias {
                kind: AliasKind::Field,
                collection: "people".into(),
                old_key: "nick".into(),
                new_key: "handle".into(),
                expires: NOW + 60,
                created: NOW - 30,
            },
            KeyAlias {
                kind: AliasKind::Collection,
                collection: String::new(),
                old_key: "posts".into(),
                new_key: "articles".into(),
                expires: NOW + 100,
                created: NOW - 20,
            },
            KeyAlias {
                kind: AliasKind::Field,
                collection: "articles".into(),
                old_key: "name".into(),
                new_key: "title".into(),
                expires: NOW + 50,
                created: NOW - 40,
            },
            KeyAlias {
                kind: AliasKind::Field,
                collection: "articles".into(),
                old_key: "gone".into(),
                new_key: "kept".into(),
                expires: NOW - 1,
                created: NOW - 50,
            },
        ],
        ..Default::default()
    }
}

#[test]
fn an_alias_works_until_it_expires_and_not_after() {
    let s = snap();
    assert!(s.collection_alias("posts", NOW).is_some());
    assert!(
        s.collection_alias("posts", NOW + 100).is_none(),
        "the end of the period is the first moment it does not work"
    );
    assert!(s.field_alias("articles", "name", NOW).is_some());
    assert!(
        s.field_alias("people", "name", NOW).is_none(),
        "an alias belongs to its collection"
    );
    assert!(s.field_alias("articles", "gone", NOW).is_none(), "expired");
    assert!(s.collection_alias("articles", NOW).is_none());
}

#[test]
fn a_collection_in_the_path_is_read_as_its_new_key_on_every_route_that_names_one() {
    let s = snap();
    for (path, want) in [
        ("/items/posts", "/items/articles"),
        ("/items/posts/7", "/items/articles/7"),
        ("/collections/posts", "/collections/articles"),
        ("/fields/posts", "/fields/articles"),
        ("/fields/posts/name", "/fields/articles/title"),
    ] {
        let t = translate(&s, (path, None, None), NOW).unwrap();
        assert_eq!(t.path, want, "{path}");
        assert!(!t.used.is_empty());
    }
    for left_alone in [
        "/items/articles",
        "/users",
        "/roles/x",
        "/items",
        "/server/health",
    ] {
        assert!(
            translate(&s, (left_alone, None, None), NOW).is_none(),
            "{left_alone}"
        );
    }
    assert!(
        translate(&s, ("/items/posts", None, None), NOW + 1000).is_none(),
        "after the period nothing is read through it"
    );
}

#[test]
fn the_fields_sort_and_filter_of_a_query_read_the_old_field_keys() {
    let s = snap();
    let q = pairs(&[
        ("fields", "id,name,author.name,*"),
        ("sort", "-name,id"),
        (
            "filter",
            r#"{"_or":[{"name":{"_eq":"a"}},{"views":1}],"name":"b"}"#,
        ),
        ("limit", "5"),
        ("search", "name"),
        ("aggregate[sum]", "views,name"),
        ("aggregate", r#"{"max":["name"],"count":"*"}"#),
        (
            "fields",
            "author.nick,author.mentor.nick,author.*,author.nosuch",
        ),
        ("sort", "-author.mentor.nick"),
        ("filter", r#"{"author":{"nick":{"_eq":"x"}}}"#),
        ("fields[]", "name,author.nick"),
        ("sort[]", "-author.nick"),
    ]);
    let t = translate(&s, ("/items/articles", Some(&q), None), NOW).unwrap();
    let out = t.query.unwrap();
    assert_eq!(
        out[0].1, "id,title,author.name,*",
        "a key that is not an alias of the related collection is left as it is"
    );
    assert_eq!(out[1].1, "-title,id");
    let filter: serde_json::Value = serde_json::from_str(&out[2].1).unwrap();
    assert_eq!(
        filter,
        json!({"_or": [{"title": {"_eq": "a"}}, {"views": 1}], "title": "b"})
    );
    assert_eq!(
        (out[3].1.as_str(), out[4].1.as_str()),
        ("5", "name"),
        "other parameters are not touched"
    );
    relation_keys_read_in_their_collection(&out);
}

/// An aggregate reads the collection's own keys (the server refuses a path through a relation there), and the keys of a related
/// collection are read through its aliases, at any depth: `fields`, `sort` (also as `fields[]` and `sort[]`) and `filter` (JSON).
fn relation_keys_read_in_their_collection(out: &[(String, String)]) {
    assert_eq!(out[5].1, "views,title");
    let agg: serde_json::Value = serde_json::from_str(&out[6].1).unwrap();
    assert_eq!(agg, json!({"max": ["title"], "count": "*"}));
    assert_eq!(
        out[7].1, "author.handle,author.mentor.handle,author.*,author.nosuch",
        "two levels, a wildcard, and an unknown key stays"
    );
    assert_eq!(out[8].1, "-author.mentor.handle", "a descending sort path");
    let filter: serde_json::Value = serde_json::from_str(&out[9].1).unwrap();
    assert_eq!(filter, json!({"author": {"handle": {"_eq": "x"}}}));
    assert_eq!(out[10].1, "title,author.handle", "the list form of fields");
    assert_eq!(out[11].1, "-author.handle", "the list form of sort");
}

#[test]
fn the_bracket_form_of_a_filter_reads_the_old_field_keys() {
    let q = pairs(&[
        ("filter[name][_eq]", "a"),
        ("filter[_or][0][name][_eq]", "b"),
        ("filter[views][_gt]", "1"),
        ("filter[author][nick][_eq]", "x"),
        ("filter[author][mentor][nick][_eq]", "y"),
    ]);
    let t = translate(&snap(), ("/items/articles", Some(&q), None), NOW).unwrap();
    let keys: Vec<&str> = t.query.iter().flatten().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "filter[title][_eq]",
            "filter[_or][0][title][_eq]",
            "filter[views][_gt]",
            "filter[author][handle][_eq]",
            "filter[author][mentor][handle][_eq]"
        ],
        "the first word that is not _or or an index is the field"
    );
    // Issue #1581: a filter deeper than the query parser reads is not walked; it goes on as it is, to be refused.
    let read = |parts: usize| {
        let deep = format!("filter[name]{}", "[a]".repeat(parts - 1));
        let q = pairs(&[(deep.as_str(), "x")]);
        let t = translate(&snap(), ("/items/articles", Some(&q), None), NOW)?;
        t.query.map(|q| q[0].0.clone())
    };
    let at_the_limit = format!("filter[title]{}", "[a]".repeat(126));
    assert_eq!(read(127), Some(at_the_limit));
    assert_eq!(read(128), None);
}

#[test]
fn the_keys_of_a_write_read_the_old_field_keys_and_the_values_stay() {
    let s = snap();
    let body = json!({"name": "name", "views": 3});
    let t = translate(&s, ("/items/articles/7", None, Some(&body)), NOW).unwrap();
    assert_eq!(t.body, Some(json!({"title": "name", "views": 3})));
    // A nested write (an object or a list under a relation key) reads its keys in the related collection.
    let nested =
        json!({"author": {"nick": "n", "mentor": {"nick": "m"}}, "coauthors": [{"nick": "a"}, 4]});
    let t = translate(&s, ("/items/articles/7", None, Some(&nested)), NOW).unwrap();
    let want = json!({"author": {"handle": "n", "mentor": {"handle": "m"}}, "coauthors": [{"handle": "a"}, 4]});
    assert_eq!(t.body, Some(want));
    let many = json!([{"name": "a"}, {"name": "b"}]);
    let t = translate(&s, ("/items/articles", None, Some(&many)), NOW).unwrap();
    assert_eq!(t.body, Some(json!([{"title": "a"}, {"title": "b"}])));
    // The body of a schema route is not an item: its keys are not field keys.
    let schema = json!({"name": "x"});
    assert!(
        translate(&s, ("/collections/posts", None, Some(&schema)), NOW)
            .unwrap()
            .body
            == Some(schema)
    );
}

#[test]
fn the_sunset_is_the_first_end_of_the_periods_a_request_used() {
    let s = snap();
    let q = pairs(&[("fields", "name")]);
    let t = translate(&s, ("/items/posts", Some(&q), None), NOW).unwrap();
    assert_eq!(t.used.len(), 2);
    assert_eq!(sunset(&t.used), Some(NOW + 50));
    assert_eq!(sunset(&[]), None);
    // `Deprecation` says when the first of the old keys was made (the oldest rename of the keys used).
    assert_eq!(deprecated_since(&t.used), Some(NOW - 40));
    assert_eq!(deprecated_since(&[]), None);
    // A key read through a relation is used too, and its own period ends the notice.
    let nick = pairs(&[("fields", "author.nick")]);
    let t = translate(&s, ("/items/articles", Some(&nick), None), NOW).unwrap();
    assert_eq!(t.used.len(), 1);
    assert_eq!(t.used[0].old_key, "nick");
    assert_eq!(sunset(&t.used), Some(NOW + 60));
    assert_eq!(deprecated_since(&t.used), Some(NOW - 30));
}

#[test]
fn a_snapshot_without_aliases_reads_every_request_as_it_is() {
    assert!(translate(&Snapshot::default(), ("/items/posts", None, None), NOW).is_none());
}

#[test]
fn sunset_is_an_http_date() {
    assert_eq!(http_date(784_111_777), "Sun, 06 Nov 1994 08:49:37 GMT");
    assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
}
