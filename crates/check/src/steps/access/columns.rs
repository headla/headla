//! Column grants hide a column on read and refuse it on write; anonymous
//! callers see only published articles.

use super::{scalar, Proof};
use crate::target::{Request, Target};
use headla::Started;
use serde_json::{json, Value};

fn grant(columns: Value) -> Value {
    json!({"role": "author", "collection": "articles", "privilege": "update", "effect": "allow", "columns": columns})
}

/// Anonymous reads hide `email`; filtering on it is refused. Returns (hidden, filter status).
async fn anon_reads(t: &Target) -> (bool, u16) {
    let authors = t.call(Request::new("GET", "/items/authors")).await;
    let hidden = authors
        .data()
        .as_array()
        .map(|a| {
            !a.is_empty()
                && a.iter()
                    .all(|x| x.get("email").is_none() && x.get("name").is_some())
        })
        .unwrap_or(false);
    (hidden && model_hides_email(t).await, reads_as_missing(t).await)
}

/// A filter on the hidden `email` and one on a column that does not exist: the answer to both when it is the same apart from the name
/// (issue #1377), else 0.
async fn reads_as_missing(t: &Target) -> u16 {
    let mut told = vec![];
    for name in ["email", "nope"] {
        let uri = format!("/items/authors?filter[{name}][_eq]=x");
        let answer = t.call(Request::new("GET", &uri)).await;
        told.push((answer.status, format!("{:?}", answer.body).replace(name, "")));
    }
    if told[0] == told[1] {
        told[0].0
    } else {
        0
    }
}

/// The field list shows the anonymous caller no column it may not use (issue #577): `authors.email` is left out of `/fields/authors`,
/// and asking for it answers 403, as for a field that does not exist.
async fn model_hides_email(t: &Target) -> bool {
    let fields = t.call(Request::new("GET", "/fields/authors")).await;
    let names: Vec<&str> = fields
        .data()
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["field"].as_str())
        .collect();
    let one = t.call(Request::new("GET", "/fields/authors/email")).await;
    names.contains(&"name") && !names.contains(&"email") && one.status == 403
}

/// The same hidden column reached through the relation of the articles (issue #302): filter, sort and aggregate, each refused
/// as a column that does not exist (issue #1377).
async fn related_reads(t: &Target) -> Vec<u16> {
    let mut seen = vec![];
    for uri in [
        "/items/articles?filter[author][email][_eq]=mara@example.com",
        "/items/articles?sort=author.email",
        "/items/articles?aggregate[max]=author.email",
    ] {
        seen.push(t.call(Request::new("GET", uri)).await.status);
    }
    seen
}

/// The author limited to title and body: (grant, views write, title write) statuses.
async fn limited_writes(t: &Target, admin: Option<&str>) -> (u16, u16, u16) {
    let set = |cols| {
        Request::new("POST", "/permissions")
            .token(admin)
            .body(grant(cols))
    };
    let limit = t.call(set(json!(["title", "body"]))).await;
    let author = t.login("author@example.com", crate::password::demo()).await;
    let patch = |body| {
        Request::new("PATCH", "/items/articles/1")
            .token(author.as_deref())
            .body(body)
    };
    let bad = t.call(patch(json!({"views": 5}))).await;
    let good = t
        .call(patch(
            json!({"title": "Getting started with headless content"}),
        ))
        .await;
    let _ = t.call(set(Value::Null)).await;
    (limit.status, bad.status, good.status)
}

pub(super) async fn column_grants(t: &Target, admin: &str, p: &mut Proof) {
    let (hidden, by_email) = anon_reads(t).await;
    let related = related_reads(t).await;
    let (limit, bad, good) = limited_writes(t, Some(admin)).await;
    p.check(
        hidden && by_email == 400 && related.iter().all(|s| *s == 400) && limit == 200 && bad == 403 && good == 200,
        "column grants: anon reads authors without email (also absent from the field list) and filtering on email is refused in the words of a missing column (400), also through the articles' author (filter, sort, aggregate); author limited to title/body gets 403 writing views, 200 writing title".into(),
        format!("columns: email hidden {hidden}, filter {by_email}, through the author {related:?}, grant {limit}, views {bad}, title {good}"),
    );
}

pub(super) async fn anon_sees_published(t: &Target, local: &Started, p: &mut Proof) {
    let anon = t
        .call(Request::new(
            "GET",
            "/items/articles?fields=status&limit=-1",
        ))
        .await;
    let statuses: Vec<String> = anon
        .data()
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["status"].as_str().map(String::from))
        .collect();
    let published = scalar(
        local,
        "SELECT count(*) FROM articles WHERE status = 'published'",
        None,
    )
    .await;
    p.check(
        !statuses.is_empty()
            && statuses.iter().all(|s| s == "published")
            && statuses.len() as i64 == published,
        format!("anon sees only the {} published articles", statuses.len()),
        format!("anon saw {statuses:?}"),
    );
}
