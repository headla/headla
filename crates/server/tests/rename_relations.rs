//! Old keys of renamed fields read through relations (issue #224): the old key of a field of a related collection answers as the new
//! key in `fields`, `sort`, `filter` and a nested write, and an aggregate reads the collection's own old keys only. Moved out of
//! `rename.rs`, which holds the renames of a collection and its own fields, to keep each file under 300 lines.

mod common;

use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// Each place a request names a key, asked with the old key of a related collection's field and with the new one: the answers are the
/// same, and only the old one says `Deprecation` and `Sunset`.
async fn same_answer(s: &Services, token: &str, old: &str, new: &str) {
    let via_old = send(s, "GET", old, Some(token), Value::Null).await;
    let via_new = send(s, "GET", new, Some(token), Value::Null).await;
    assert_eq!(via_old.status, 200, "{old}: {:?}", via_old.body);
    assert_eq!(via_new.status, 200, "{new}: {:?}", via_new.body);
    assert!(is_rfc_date(&via_old.first("deprecation")), "{old}");
    assert!(via_old.first("sunset").ends_with("GMT"), "{old}");
    assert!(via_new.header("deprecation").is_empty(), "{new}");
    assert!(
        via_new.body["data"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{new} finds rows"
    );
    assert_eq!(
        via_old.body["data"], via_new.body["data"],
        "{old} answers as {new}"
    );
}

/// Renames `authors.name` to `full_name`, `articles.slug` to `permalink` and `tags.name` to `label` (each with an alias), after making
/// `tags` and the many-to-many relation `articles.topics` to it.
async fn renames_across_a_relation(s: &Services, admin: &str) {
    let tags = json!({"collection": "tags", "fields": [{"field": "name", "type": "string"}]});
    assert_eq!(
        send(s, "POST", "/collections", Some(admin), tags)
            .await
            .status,
        200
    );
    let m2m =
        json!({"kind": "m2m", "collection": "articles", "related": "tags", "alias": "topics"});
    let made = send(s, "POST", "/relations", Some(admin), m2m).await;
    assert_eq!(made.status, 200, "{:?}", made.body);
    // The order of the links is Headla's to write by its name, so the junction keeps it (issue #1840).
    let order = "/fields/articles_tags/link_order";
    let to = json!({"to": "position"});
    let refused = send(s, "POST", &format!("{order}/rename"), Some(admin), to).await;
    assert_eq!(refused.status, 400, "{:?}", refused.body);
    let said = refused.body.to_string();
    assert!(said.contains("cannot be renamed"), "{said}");
    let kept = send(s, "GET", order, Some(admin), Value::Null).await;
    assert_eq!(kept.status, 200, "{:?}", kept.body);
    for (uri, to) in [
        ("/fields/authors/name/rename", "full_name"),
        ("/fields/tags/name/rename", "label"),
        ("/fields/articles/slug/rename", "permalink"),
    ] {
        let renamed = send(
            s,
            "POST",
            uri,
            Some(admin),
            json!({"to": to, "alias_days": 30}),
        )
        .await;
        assert_eq!(renamed.status, 200, "{uri}: {:?}", renamed.body);
    }
}

/// A nested write that names the old key of the related collection makes the row under the new key and says `Deprecation`.
async fn a_nested_write_reads_the_old_key(s: &Services, admin: &str) {
    let body = json!({"status": "draft", "title": "Nested", "slug": "nested-tag", "author": 1, "topics": [{"name": "news"}]});
    let made = send(s, "POST", "/items/articles", Some(admin), body).await;
    assert_eq!(made.status, 200, "{:?}", made.body);
    assert!(
        is_rfc_date(&made.first("deprecation")),
        "the nested write names an old key"
    );
    let uri = format!(
        "/items/articles/{}?fields=topics.label",
        made.body["data"]["id"]
    );
    let read = send(s, "GET", uri.as_str(), Some(admin), Value::Null).await;
    assert_eq!(
        read.body["data"]["topics"][0]["label"], "news",
        "{:?}",
        read.body
    );
    every_form_of_a_write_reads_the_old_key(s, admin, &made.body["data"]["id"]).await;
    a_field_named_by_both_keys_is_refused(s, admin, &made.body["data"]["id"]).await;
}

/// The labels of the topics of an article that was read, in the order of the alphabet.
fn labels(article: &Value) -> Vec<&str> {
    let topics = article["data"]["topics"].as_array().into_iter().flatten();
    let mut labels: Vec<&str> = topics.filter_map(|t| t["label"].as_str()).collect();
    labels.sort_unstable();
    labels
}

/// What is stored where a refused write could leave something: the articles with their topics, the tags and the schedules at `schedules`.
async fn stored(s: &Services, admin: &str, schedules: &str) -> Vec<Value> {
    let all = "/items/articles?fields=*,topics.*&sort=id&limit=-1";
    let mut found = vec![];
    for uri in [all, "/items/tags?sort=id&limit=-1", schedules] {
        let a = send(s, "GET", uri, Some(admin), Value::Null).await;
        assert_eq!(a.status, 200, "{uri}: {:?}", a.body);
        found.push(a.body["data"].clone());
    }
    found
}

/// The other forms of a write (issue #1604): an object of changes of a list relation, the batch form of a `PATCH`, and a schedule.
async fn every_form_of_a_write_reads_the_old_key(s: &Services, admin: &str, article: &Value) {
    let uri = format!("/items/articles/{article}");
    let topics = format!("{uri}?fields=permalink,topics.id,topics.label");
    let before = send(s, "GET", &topics, Some(admin), Value::Null).await.body;
    let news = &before["data"]["topics"][0]["id"];
    let changes = json!({"topics": {"create": [{"name": "sport"}], "update": [{"id": news, "name": "world"}]}});
    let batch = json!({"keys": [article], "data": {"slug": "batch-tag"}});
    let later = json!({"run_at": "2030-06-01T09:00:00Z", "action": "change", "changes": {"slug": "later-tag"}});
    let schedules = format!("{uri}/schedules");
    let mut answers = vec![];
    for (method, uri, body) in [
        ("PATCH", uri.as_str(), changes),
        ("PATCH", "/items/articles", batch),
        ("POST", schedules.as_str(), later),
    ] {
        let a = send(s, method, uri, Some(admin), body).await;
        assert_eq!(a.status, 200, "{method} {uri}: {:?}", a.body);
        assert!(is_rfc_date(&a.first("deprecation")), "{method} {uri}");
        answers.push(a.body);
    }
    assert_eq!(
        answers[2]["data"]["changes"],
        json!({"permalink": "later-tag"})
    );
    let after = send(s, "GET", &topics, Some(admin), Value::Null).await.body;
    assert_eq!(after["data"]["permalink"], "batch-tag", "{after}");
    assert_eq!(labels(&after), ["sport", "world"], "{after}");
}

/// The requests that give one field by both of its keys (`[slug, name]`: one object of each kind), with the old key the 400 must name.
fn refused_requests(
    article: &Value,
    [slug, name]: [&Value; 2],
) -> Vec<(&'static str, String, Value, &'static str)> {
    let uri = format!("/items/articles/{article}");
    let mut new = slug.clone();
    new["title"] = "Both keys".into();
    new["status"] = "draft".into();
    let later = json!({"run_at": "2030-06-02T09:00:00Z", "action": "change", "changes": slug});
    let schedules = format!("{uri}/schedules");
    vec![
        ("POST", "/items/articles".into(), new, "slug"),
        ("PATCH", uri.clone(), slug.clone(), "slug"),
        ("PATCH", uri.clone(), json!({"topics": [name]}), "name"),
        ("PATCH", uri, json!({"topics": {"create": [name]}}), "name"),
        (
            "PATCH",
            "/items/articles".into(),
            json!({"keys": [article], "data": slug}),
            "slug",
        ),
        ("POST", schedules, later, "slug"),
    ]
}

/// The old and the new key of one field in one object of a write are one key given twice (issue #1623): a 400 that names the old key, as for a
/// field that does not exist, and nothing is saved. In two items of a list each key works.
async fn a_field_named_by_both_keys_is_refused(s: &Services, admin: &str, article: &Value) {
    let uri = format!("/items/articles/{article}");
    let schedules = format!("{uri}/schedules");
    let before = stored(s, admin, &schedules).await;
    let slugs = [
        r#"{"slug": "one", "permalink": "two"}"#,
        r#"{"permalink": "two", "slug": "one"}"#,
    ];
    let names = [
        r#"{"name": "one", "label": "two"}"#,
        r#"{"label": "two", "name": "one"}"#,
    ];
    for (slug, name) in slugs.into_iter().zip(names) {
        let [slug, name] = [slug, name].map(|t| serde_json::from_str::<Value>(t).unwrap());
        for (method, uri, body, old) in refused_requests(article, [&slug, &name]) {
            let (method, uri) = (method, uri.as_str());
            let a = send(s, method, uri, Some(admin), body.clone()).await;
            assert_eq!(a.status, 400, "{method} {uri} {body}: {:?}", a.body);
            assert!(a.body.to_string().contains(old), "{body}: {:?}", a.body);
            assert!(a.header("deprecation").is_empty(), "{method} {uri} {body}");
        }
    }
    assert_eq!(
        stored(s, admin, &schedules).await,
        before,
        "nothing was saved"
    );
    let two = json!({"topics": [{"name": "old"}, {"label": "new"}]});
    let a = send(s, "PATCH", &uri, Some(admin), two).await;
    assert_eq!(a.status, 200, "{:?}", a.body);
    let read = format!("{uri}?fields=topics.label");
    let after = send(s, "GET", &read, Some(admin), Value::Null).await.body;
    assert_eq!(labels(&after), ["new", "old"], "{after}");
}

/// The old key of a field of a related collection, and of a field that is a many-to-many relation's target, works in `fields`,
/// `sort`, `filter` (JSON and bracket form) and a nested write; an aggregate reads the collection's own old keys. The closest test
/// is `the_old_key_answers_with_deprecation_until_it_ends` above: it renames the collection and its own fields, while a relation
/// needs a second collection, made here. Each place is one pair of requests, checked by `same_answer`.
#[tokio::test]
async fn an_old_key_of_a_related_collection_answers_as_the_new_key_in_every_place() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        renames_across_a_relation(&s, &admin).await;
        let places = [
            ("/items/articles?fields=title,author.name", "/items/articles?fields=title,author.full_name"),
            ("/items/articles?sort=-author.name", "/items/articles?sort=-author.full_name"),
            ("/items/articles?filter[author][name][_not_null]=true", "/items/articles?filter[author][full_name][_not_null]=true"),
            (
                "/items/articles?filter=%7B%22author%22%3A%7B%22name%22%3A%7B%22_not_null%22%3Atrue%7D%7D%7D",
                "/items/articles?filter=%7B%22author%22%3A%7B%22full_name%22%3A%7B%22_not_null%22%3Atrue%7D%7D%7D",
            ),
            ("/items/articles?fields=topics.name", "/items/articles?fields=topics.label"),
            // Aggregates read the collection's own fields: the old key of `slug` is read.
            ("/items/articles?aggregate[countDistinct]=slug", "/items/articles?aggregate[countDistinct]=permalink"),
            (
                "/items/articles?aggregate=%7B%22countDistinct%22%3A%5B%22slug%22%5D%7D",
                "/items/articles?aggregate=%7B%22countDistinct%22%3A%5B%22permalink%22%5D%7D",
            ),
        ];
        for (old, new) in places {
            same_answer(&s, &admin, old, new).await;
        }
        // A path through a relation is refused in an aggregate, for the new key too; the old key is not read there, so the refusal
        // names the key as it was sent, without the notice.
        let refused_old = send(&s, "GET", "/items/articles?aggregate[max]=author.name", Some(admin.as_str()), Value::Null).await;
        let refused_new = send(&s, "GET", "/items/articles?aggregate[max]=author.full_name", Some(admin.as_str()), Value::Null).await;
        assert_eq!((refused_old.status, refused_new.status), (400, 400));
        assert!(refused_old.body["detail"].as_str().is_some_and(|d| d.contains("author.name")), "{:?}", refused_old.body);
        assert!(refused_old.header("deprecation").is_empty());
        a_nested_write_reads_the_old_key(&s, &admin).await;
    })
    .await;
}

/// `Deprecation: @<unix time>` (RFC 9745), the only form the API sends.
fn is_rfc_date(value: &str) -> bool {
    value
        .strip_prefix('@')
        .is_some_and(|n| n.parse::<u64>().is_ok())
}
