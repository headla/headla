//! Keys of 63 characters, the most PostgreSQL keeps of a name (issue #1857): two collections whose keys share their first 60 are linked
//! by a link table whose own keys fit, and a key of 64 is refused. Their constraints and indexes are in `crates/db/tests/long_keys.rs`.
//!
//! The closest test is `posts_are_saved_with_their_tags` in `relation_fields.rs`: its blog has short keys, which are never cut.

mod collections_common;

use collections_common::collection_of;
use headla_core::model::recipes::RelationRequest;
use headla_core::{ApiError, Caller, Field, FieldType, Query};
use headla_testkit::{with_env, Env};
use serde_json::json;

/// A key of 63 characters whose first 60 are always the same for one `letter`.
fn long(letter: &str, end: &str) -> String {
    let key = format!("{}{end}", letter.repeat(60));
    assert_eq!(key.len(), 63);
    key
}

/// The collection `name` with the text fields `first` and `second`.
async fn make(env: &Env, name: &str, (first, second): (&str, &str)) {
    let sys = Caller::system(None);
    let schema = &env.services.schema;
    let c = collection_of(name, "number", first, false);
    schema.create_collection(c, &sys).await.unwrap();
    let f = Field::new(second, FieldType::String);
    schema.create_field(name, f, &sys).await.unwrap();
}

#[tokio::test]
async fn two_collections_with_long_keys_are_linked() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let (a, b, title) = (long("c", "aaa"), long("c", "bbb"), "title");
        make(&env, &a, (title, "note")).await;
        make(&env, &b, (title, "note")).await;
        let request = RelationRequest {
            collection: a.clone(),
            related: b.clone(),
            alias: Some("others".into()),
            ..Default::default()
        };
        let schema = &env.services.schema;
        schema.create_relation("m2m", &request, &sys).await.unwrap();
        let items = &env.services.items;
        let new = json!({"title": "A", "others": [{"title": "B"}]});
        let id = items.create(&a, &new, &sys).await.unwrap();
        let query = Query {
            fields: vec!["others.title".into()],
            ..Default::default()
        };
        let read = items.get(&a, id, &query, &sys).await.unwrap();
        assert_eq!(read, json!({"others": [{"title": "B"}]}));
        // The keys of the link table are the ones PostgreSQL keeps: none is cut.
        let own = schema.find(&a).await.unwrap();
        let alias = own.field("others").unwrap();
        let junction = alias.junction_collection.clone().unwrap();
        let columns: Vec<String> = sqlx::query_scalar(
            "SELECT attname::text FROM pg_attribute WHERE attrelid = $1::regclass AND attnum > 1 AND atttypid = 'bigint'::regtype",
        )
        .bind(&junction)
        .fetch_all(&env.db.pool)
        .await
        .unwrap();
        let named = [alias.junction_field.clone(), alias.related_field.clone()];
        assert_eq!(columns, named.map(Option::unwrap));
        schema.delete_collection(&b, &sys).await.unwrap();
        assert!(schema.find(&a).await.unwrap().field("others").is_none());
    })
    .await;
}

#[tokio::test]
async fn a_key_of_64_characters_is_refused() {
    with_env(false, |env| async move {
        let sys = Caller::system(None);
        let schema = &env.services.schema;
        let key = "k".repeat(64);
        let c = collection_of(&key, "number", "title", false);
        let refused = schema.create_collection(c, &sys).await;
        assert!(matches!(refused, Err(ApiError::InvalidPayload(m)) if m.starts_with("Collection names use")));
        make(&env, "pages", ("title", "note")).await;
        let refused = schema.create_field("pages", Field::new(&key, FieldType::String), &sys).await;
        assert!(matches!(refused, Err(ApiError::InvalidPayload(m)) if m.starts_with("Field names use")));
    })
    .await;
}
