//! Shared by the item and relation tests against PostgreSQL (issue #533): a new collection with one text field, and a query
//! from URL pairs. Each test file uses some of it.

#![allow(dead_code)]

use headla_core::model::recipes::RelationRequest;
use headla_core::{Caller, Field, FieldType, Key, Query};
use headla_services::{NewCollection, Upload};
use headla_testkit::{Env, ADMIN_PW};

/// A new collection `name` of the ID type `id_type` with one text field `field`, required or not.
pub fn collection_of(name: &str, id_type: &str, field: &str, required: bool) -> NewCollection {
    let mut f = Field::new(field, FieldType::String);
    f.required = required;
    NewCollection {
        name: name.into(),
        id_type: id_type.into(),
        search_language: String::new(),
        is_single: false,
        icon: String::new(),
        color: String::new(),
        description: String::new(),
        fields: vec![f],
    }
}

/// A new collection `name` of the ID type `id_type` with a required text field `title`.
pub fn titled(name: &str, id_type: &str) -> NewCollection {
    collection_of(name, id_type, "title", true)
}

/// A text file that holds `words`, uploaded by the administrator of the demo; its key.
pub async fn text_file(env: &Env, words: &str) -> Key {
    let up = Upload {
        filename: "notes.txt".into(),
        bytes: words.into(),
        ..Upload::default()
    };
    let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
    let file = env.services.files.upload(up, &admin).await.unwrap();
    Key::Number(file["id"].as_i64().unwrap())
}

/// A query from URL pairs, such as `("filter[author][_eq]", key)`.
pub fn query(pairs: &[(&str, &str)]) -> Query {
    let pairs: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Query::parse(&pairs).unwrap_or_else(|e| panic!("{e}"))
}

/// posts (title), tags (name) and comments (text); posts have `tags` (many-to-many) and `comments` (one-to-many).
pub async fn blog(env: &Env, sys: &Caller) {
    let schema = &env.services.schema;
    for (name, field) in [("posts", "title"), ("tags", "name"), ("comments", "text")] {
        schema
            .create_collection(collection_of(name, "number", field, field == "title"), sys)
            .await
            .unwrap();
    }
    for (kind, field, related) in [("m2m", None, "tags"), ("o2m", Some("post"), "comments")] {
        let request = RelationRequest {
            junction_id_type: None,
            collection: "posts".into(),
            related: related.into(),
            field: field.map(String::from),
            alias: Some(related.into()),
            ..Default::default()
        };
        schema.create_relation(kind, &request, sys).await.unwrap();
    }
}
