//! The data model the rename tests start from: articles (title, author, tags, comments), people, comments, a junction and tags, with grants and row policies.

use crate::access::{Grant, RowPolicy};
use crate::model::rename::Change;
use crate::model::{relations, Collection, Field, FieldType, Snapshot};
use serde_json::{json, Value};

pub fn m2o(name: &str, to: &str) -> Field {
    relations::kind("m2o")
        .map(|k| k.define(name, to))
        .unwrap_or_else(|| Field::new(name, FieldType::String))
}

/// A collection with the primary key and these fields.
fn collection(name: &str, fields: Vec<Field>) -> Collection {
    let mut all = vec![Field::primary_key()];
    all.extend(fields);
    Collection {
        collection: name.into(),
        fields: all,
        ..Default::default()
    }
}

/// articles (title, author -> people, tags through articles_tags, comments pointing back), people (name), comments (article, text).
fn collections() -> Vec<Collection> {
    let mut tags = relations::kind("m2m")
        .map(|k| k.define("tags", "tags"))
        .unwrap_or_default_field();
    tags.junction_collection = Some("articles_tags".into());
    tags.junction_field = Some("articles_id".into());
    tags.related_field = Some("tags_id".into());
    let mut comments = relations::kind("o2m")
        .map(|k| k.define("comments", "comments"))
        .unwrap_or_default_field();
    comments.related_field = Some("article".into());
    let title = Field::new("title", FieldType::String);
    let mut articles = collection(
        "articles",
        vec![title, m2o("author", "people"), tags, comments],
    );
    articles.title_field = Some("title".into());
    let text = Field::new("text", FieldType::String);
    vec![
        articles,
        collection("people", vec![Field::new("name", FieldType::String)]),
        collection("comments", vec![m2o("article", "articles"), text]),
        collection(
            "articles_tags",
            vec![m2o("articles_id", "articles"), m2o("tags_id", "tags")],
        ),
        collection("tags", vec![Field::new("name", FieldType::String)]),
    ]
}

/// The editor may read two columns of articles, update them, and read people.
fn grants() -> Vec<Grant> {
    let grant = |coll: &str, privilege: &str, columns: Option<Vec<&str>>| Grant {
        id: 0,
        role_id: "editor".into(),
        collection: coll.into(),
        privilege: privilege.into(),
        effect: "allow".into(),
        columns: columns.map(|c| c.into_iter().map(String::from).collect()),
        presets: None,
    };
    vec![
        grant("articles", "select", Some(vec!["title", "author"])),
        grant("articles", "update", None),
        grant("people", "select", None),
    ]
}

/// Four row policies of the editor: three name `title` (one through a relation, one in a function), one does not.
fn policies() -> Vec<RowPolicy> {
    let policy = |id: i64, coll: &str, using: Value| RowPolicy {
        id,
        role_id: "editor".into(),
        collection: coll.into(),
        privilege: "select".into(),
        name: format!("policy {id}"),
        using_expr: Some(using),
        check_expr: None,
    };
    let both =
        json!({"_and": [{"title": {"_contains": "a"}}, {"author": {"name": {"_eq": "title"}}}]});
    vec![
        policy(1, "articles", both),
        policy(
            2,
            "comments",
            json!({"article": {"title": {"_eq": "x"}}, "text": {"_neq": "title"}}),
        ),
        policy(3, "people", json!({"name": {"_eq": "Ada"}})),
        policy(4, "articles", json!({"year(title)": {"_eq": 2026}})),
    ]
}

/// The data model the tests start from.
pub fn snap() -> Snapshot {
    Snapshot {
        collections: collections(),
        grants: grants(),
        row_policies: policies(),
        ..Default::default()
    }
}

pub trait OrDefault {
    fn unwrap_or_default_field(self) -> Field;
}

impl OrDefault for Option<Field> {
    fn unwrap_or_default_field(self) -> Field {
        self.unwrap_or_else(|| Field::new("x", FieldType::String))
    }
}

pub fn field_change(coll: &str, old: &str, new: &str) -> Change {
    Change::Field {
        collection: coll.into(),
        old: old.into(),
        new: new.into(),
    }
}

pub fn collection_change(old: &str, new: &str) -> Change {
    Change::Collection {
        old: old.into(),
        new: new.into(),
    }
}
