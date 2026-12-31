//! Old keys of what the caller may not use stay as they were sent (issue #1429). The model is that of `aliases_tests.rs`: `articles` was
//! `posts`, its `title` was `name`, and the `handle` of `people` was `nick`; the tests there read it as a caller who may use everything.

use super::super::tests::{snap, NOW};
use super::super::translate;
use super::*;
use crate::items::pairs;
use serde_json::json;

/// The request `(method, path, query, body)` as a caller reads it who may make each use but those `hidden` names: (use, collection, field), where
/// an empty field is the collection itself. None when it stays as it was sent.
fn read(
    hidden: &[(Use, &str, &str)],
    (method, path, query, body): (&str, &str, &[(&str, &str)], serde_json::Value),
) -> Option<(String, Vec<String>, serde_json::Value)> {
    let query = pairs(query);
    let may = |makes: Use, coll: &str, field: Option<&str>| {
        !hidden.contains(&(makes, coll, field.unwrap_or_default()))
    };
    let request = (method, path, Some(query.as_slice()), Some(&body));
    let t = translate(&snap(), request, NOW, &may)?;
    let said = |(k, v): (String, String)| format!("{k}={v}");
    let query = t.query.into_iter().flatten().map(said).collect();
    Some((t.path, query, t.body.unwrap_or_default()))
}

#[test]
fn a_hidden_field_keeps_its_old_key_and_the_others_are_read() {
    let query = [
        ("fields", "name,author.nick"),
        ("sort", "-name"),
        ("aggregate[max]", "name"),
        ("filter[name][_eq]", "x"),
        ("filter", r#"{"name":1}"#),
    ];
    let body = json!({"name": "n", "author": {"nick": "a"}});
    let request = ("PATCH", "/items/articles/7", &query[..], body.clone());
    let sent = |author: &str| {
        vec![
            format!("fields=name,{author}"),
            "sort=-name".into(),
            "aggregate[max]=name".into(),
            "filter[name][_eq]=x".into(),
            r#"filter={"name":1}"#.into(),
        ]
    };
    // Hidden from a read only: the write still reads the old key, and the other way round.
    let (_, q, b) = read(&[(Use::Read, "articles", "title")], request.clone()).unwrap();
    assert_eq!(q, sent("author.handle"));
    assert_eq!(b, json!({"title": "n", "author": {"handle": "a"}}));
    let (_, q, b) = read(
        &[(Use::Write(UPDATE), "articles", "title")],
        request.clone(),
    )
    .unwrap();
    assert_eq!(q[1], "sort=-title");
    assert_eq!(b, json!({"name": "n", "author": {"handle": "a"}}));
    // Nothing the caller may use is named by an old key: the request is left as it is, without a notice.
    let hidden = [
        (Use::Read, "articles", "title"),
        (Use::Read, "people", "handle"),
        (Use::Write(UPDATE), "articles", "title"),
        (Use::Write(INSERT), "people", "handle"),
    ];
    assert_eq!(read(&hidden, request), None);
}

/// A relation the caller may not use leads nowhere: else the new key after it would tell that the relation is there.
#[test]
fn a_hidden_relation_leads_to_no_other_key() {
    let query = [
        ("sort", "author.nick"),
        ("filter[author][nick][_eq]", "x"),
        ("filter", r#"{"author":{"nick":1}}"#),
    ];
    let body = json!({"author": {"nick": "a"}});
    let request = ("PATCH", "/items/articles/7", &query[..], body);
    let hidden = [Use::Read, Use::Write(UPDATE)].map(|u| (u, "articles", "author"));
    assert_eq!(read(&hidden, request.clone()), None);
    assert!(read(&[], request).is_some());
}

#[test]
fn a_hidden_collection_keeps_its_old_key_in_the_path() {
    let at = |makes: Use, field: &str, path: &str| {
        let sent = ("GET", path, &[][..], json!({}));
        let read = read(&[(makes, "articles", field)], sent);
        read.map(|(path, _, _)| path)
    };
    assert_eq!(at(Use::Read, "", "/items/posts/7"), None);
    assert_eq!(at(Use::Model(SELECT), "", "/collections/posts"), None);
    assert_eq!(at(Use::Model(SELECT), "", "/fields/posts/name"), None);
    // The routes of the model ask about the use of the model, those of the items about reading.
    let model = at(Use::Read, "", "/collections/posts");
    assert_eq!(model.as_deref(), Some("/collections/articles"));
    let items = at(Use::Model(SELECT), "", "/items/posts");
    assert_eq!(items.as_deref(), Some("/items/articles"));
    // The collection is open and the field is not.
    let field = at(Use::Model(SELECT), "title", "/fields/posts/name");
    assert_eq!(field.as_deref(), Some("/fields/articles/name"));
}

/// A `*` in a path means every field: it is never looked up as a key, whatever the aliases hold.
#[test]
fn a_wildcard_is_never_an_old_key() {
    let mut model = snap();
    let mut star = model.aliases[2].clone();
    star.old_key = "*".into();
    model.aliases = vec![star];
    let query = pairs(&[("fields", "*,author.*")]);
    let parts = ("GET", "/items/articles", Some(query.as_slice()), None);
    assert_eq!(translate(&model, parts, NOW, &|_, _, _| true), None);
}

// Closest test: `a_hidden_field_keeps_its_old_key_and_the_others_are_read`, which sends one request; here the method and the address decide.
/// The caller is asked about the privilege the request needs: an item that a write holds is made or changed on its own account.
#[test]
fn a_key_is_read_for_the_privilege_the_request_needs() {
    let asked = |method: &str, path: &str, body: serde_json::Value| {
        let asked = std::cell::RefCell::new(vec![]);
        let may = |makes: Use, _: &str, field: Option<&str>| {
            asked
                .borrow_mut()
                .extend(field.map(|f| (makes, f.to_string())));
            true
        };
        translate(&snap(), (method, path, None, Some(&body)), NOW, &may);
        asked.into_inner()
    };
    let title = |makes: Use| vec![(makes, "title".to_string())];
    let body = json!({"name": "n"});
    let (batch, schedule) = (json!({"data": body}), json!({"changes": body}));
    for (method, path, sent, needed) in [
        ("POST", "/items/articles", &body, INSERT),
        ("POST", "/items/articles/7/schedules", &schedule, UPDATE),
        ("PATCH", "/items/articles/7", &body, UPDATE),
        ("PATCH", "/items/articles", &batch, UPDATE),
        ("PUT", "/items/articles/7", &body, UPDATE),
    ] {
        let found = asked(method, path, sent.clone());
        assert_eq!(found, title(Use::Write(needed)), "{method} {path}");
    }
    for (method, path, needed) in [
        ("GET", "/fields/articles/name", SELECT),
        ("HEAD", "/fields/articles/name", SELECT),
        ("PATCH", "/fields/articles/name", UPDATE),
        ("DELETE", "/fields/articles/name", DELETE),
        ("POST", "/fields/articles/name/rename", UPDATE),
    ] {
        let found = asked(method, path, json!({}));
        assert_eq!(found, title(Use::Model(needed)), "{method} {path}");
    }
    // `nick` of a person who is changed and of two who are made, in one new article, in the order of the list.
    let people = json!([{"id": 1, "nick": "a"}, {"id": null, "nick": "b"}, {"nick": "c"}]);
    let mut found = asked("POST", "/items/articles", json!({"coauthors": people}));
    found.retain(|(_, field)| field == "handle");
    let needed: Vec<Use> = found.into_iter().map(|(makes, _)| makes).collect();
    assert_eq!(needed, [UPDATE, INSERT, INSERT].map(Use::Write));
}
