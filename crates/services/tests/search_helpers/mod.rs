//! What the tests of the search share: a collection `docs` with every kind of field a search can use and four rows, and a reader of its ids.

#![allow(dead_code)]

use headla_core::model::types;
use headla_core::{Caller, Field, Query};
use headla_services::NewCollection;
use headla_testkit::{Env, ADMIN_PW};
use serde_json::json;

pub const A: &str = "3f2a9c1e-0b7d-4c55-9a1e-aa00bb11cc22";
pub const B: &str = "7d1c55e0-91ab-4f3e-8c11-0a5d2b9e6f44";

pub fn field(name: &str, kind: headla_core::FieldType, off: bool) -> Field {
    let mut f = Field::new(name, kind);
    f.searchable = f.searchable && !off;
    f
}

/// The administrator, after it made [`docs`].
pub async fn docs_as_admin(env: &Env) -> Caller {
    let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
    docs(env, &admin).await;
    admin
}

/// A collection `docs` with every kind of field a search can use, and four rows.
pub async fn docs(env: &Env, admin: &Caller) {
    let fields = vec![
        field("title", types::string::TYPE, false),
        field("ref", types::uuid::TYPE, false),
        // A long text found by its words too (issue #293).
        Field {
            full_text: true,
            ..field("note", types::text::TYPE, false)
        },
        field("n", types::integer::TYPE, false),
        field("price", types::float::TYPE, false),
        field("seen", types::date_time::TYPE, false),
        field("live", types::boolean::TYPE, false),
        field("secret", types::string::TYPE, true),
        field("tags", types::json::TYPE, false),
    ];
    let new = NewCollection {
        id_type: "number".into(),
        search_language: String::new(),
        name: "docs".into(),
        is_single: false,
        icon: String::new(),
        color: String::new(),
        description: String::new(),
        fields,
    };
    env.services
        .schema
        .create_collection(new, admin)
        .await
        .unwrap();
    let rows = [
        json!({"title": "Getting started with headless content", "ref": A, "note": format!("see {B}"), "n": 42, "price": "19.99",
               "seen": "2026-11-29T10:30:00Z", "live": true, "secret": "sesame-token", "tags": ["rustacean"]}),
        json!({"title": "Content that is headless", "note": "the answer is 42 today", "n": 7, "seen": "2026-11-30T00:00:00Z", "live": false}),
        json!({"title": "Other", "ref": B, "note": "plain", "n": 5, "live": false}),
        json!({"title": "100% sure_thing", "note": "x", "n": 1, "live": false}),
    ];
    for row in rows {
        env.services
            .items
            .create("docs", &row, admin)
            .await
            .unwrap();
    }
}

pub async fn found(env: &Env, who: &Caller, collection: &str, search: &str) -> Vec<i64> {
    let q = Query {
        fields: vec!["id".into()],
        search: Some(search.into()),
        sort: vec!["id".into()],
        limit: -1,
        ..Query::default()
    };
    let (data, _) = env.services.items.list(collection, &q, who).await.unwrap();
    data.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["id"].as_i64())
        .collect()
}

/// A role with the grants given (collection, columns; None for all), and a caller that has it (through an API token). The public role's
/// grants, which every caller also holds (issue #576), are taken away first, so the role alone decides.
pub async fn reader_with(
    env: &Env,
    admin: &Caller,
    grants: &[(&str, Option<Vec<String>>)],
) -> (String, Caller) {
    env.without_public_grants(admin).await.unwrap();
    let roles = &env.services.roles;
    let id = roles.create("Reads some", "check", admin).await.unwrap();
    for (collection, columns) in grants {
        roles
            .set_grant(
                &id,
                collection,
                "select",
                Some("allow"),
                columns.clone(),
                admin,
            )
            .await
            .unwrap();
    }
    let mut reader = Caller::anon();
    reader.token = Some("reader".into());
    reader.roles = vec![id.clone()];
    (id, reader)
}
