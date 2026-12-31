//! Test fixture for relation fields with no column: posts that have tags through the junction `posts_tags` (many-to-many)
//! and comments that point back at their post (one-to-many), over the in-memory fakes.

use crate::testing::{grant, role, services, Fakes};
use crate::Services;
use headla_core::model::relations;
use headla_core::*;
use serde_json::json;

fn collection(name: &str, fields: Vec<Field>) -> Collection {
    let mut all = vec![Field::primary_key()];
    all.extend(fields);
    Collection {
        collection: name.into(),
        fields: all,
        ..Default::default()
    }
}

fn m2o(name: &str, to: &str) -> Field {
    relations::kind("m2o")
        .map(|k| k.define(name, to))
        .unwrap_or_else(|| Field::new(name, headla_core::model::types::string::TYPE))
}

fn tags_field() -> Field {
    let mut f = relations::kind("m2m")
        .map(|k| k.define("tags", "tags"))
        .unwrap_or_else(|| Field::new("tags", headla_core::model::types::m2m::TYPE));
    f.junction_collection = Some("posts_tags".into());
    f.junction_field = Some("posts_id".into());
    f.related_field = Some("tags_id".into());
    f
}

fn comments_field() -> Field {
    let mut f = relations::kind("o2m")
        .map(|k| k.define("comments", "comments"))
        .unwrap_or_else(|| Field::new("comments", headla_core::model::types::o2m::TYPE));
    f.related_field = Some("post".into());
    f
}

/// The data model: `posts` (title, tags, comments), `tags`, `posts_tags` and `comments`; the grants are `grants`.
pub fn snap(grants: Vec<Grant>) -> Snapshot {
    let text = |n: &str| Field::new(n, headla_core::model::types::string::TYPE);
    Snapshot {
        collections: vec![
            collection("posts", vec![text("title"), tags_field(), comments_field()]),
            collection("tags", vec![text("name")]),
            collection(
                "posts_tags",
                vec![m2o("posts_id", "posts"), m2o("tags_id", "tags")],
            ),
            collection("comments", vec![text("text"), m2o("post", "posts")]),
        ],
        roles: vec![role(ANON_ROLE, false)],
        grants,
        ..Default::default()
    }
}

/// Anonymous may do `privilege` on each of `collections`.
pub fn open(privilege: &str, collections: &[&str]) -> Vec<Grant> {
    collections
        .iter()
        .map(|c| grant(ANON_ROLE, c, privilege, "allow"))
        .collect()
}

/// Services over fakes with the data model of [`snap`], holding three tags (1 news, 2 rust, 3 misc) and two posts: post 1
/// has the tags news and rust and the comment "first"; post 2 has none.
pub async fn world(grants: Vec<Grant>) -> (Services, Fakes) {
    let (s, f) = services(snap(grants));
    let sys = Caller::system(None);
    let items = &s.items;
    for name in ["news", "rust", "misc"] {
        items
            .create("tags", &json!({ "name": name }), &sys)
            .await
            .ok();
    }
    let first = json!({"title": "One", "tags": [1, 2], "comments": [{"text": "first"}]});
    items.create("posts", &first, &sys).await.ok();
    items
        .create("posts", &json!({"title": "Two"}), &sys)
        .await
        .ok();
    // The reads a test counts are its own, not the ones that made the world.
    f.items
        .link_reads
        .lock()
        .map(|mut r| r.clear())
        .unwrap_or_default();
    f.items
        .target_reads
        .lock()
        .map(|mut r| r.clear())
        .unwrap_or_default();
    f.items
        .batches
        .lock()
        .map(|mut n| *n = 0)
        .unwrap_or_default();
    (s, f)
}

/// The names of the tags of a post as the system reads them.
pub async fn tag_names(s: &Services, post: Key) -> Vec<String> {
    linked_values(s, post, "tags", "name").await
}

/// The text in `column` of each item that `field` of a post holds, as the system reads them.
pub async fn linked_values(s: &Services, post: Key, field: &str, column: &str) -> Vec<String> {
    let q = Query {
        fields: vec![format!("{field}.{column}")],
        ..Query::default()
    };
    let item = s.items.get("posts", post, &q, &Caller::system(None)).await;
    let items = item.map(|v| v[field].clone()).unwrap_or_default();
    items
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| t[column].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// How many batches the fake store ran.
pub fn batches(f: &crate::testing::Fakes) -> usize {
    f.items.batches.lock().map(|n| *n).unwrap_or_default()
}

/// How many rows of `coll` the fake store holds.
pub fn rows_of(f: &crate::testing::Fakes, coll: &str) -> usize {
    f.items
        .rows
        .lock()
        .map(|r| r.iter().filter(|x| x.0 == coll).count())
        .unwrap_or_default()
}

/// The grants of a caller that may read and write every collection of the world.
pub fn everything() -> Vec<Grant> {
    let mut g = vec![];
    for privilege in ["select", "insert", "update", "delete"] {
        g.extend(open(
            privilege,
            &["posts", "tags", "posts_tags", "comments"],
        ));
    }
    g
}
