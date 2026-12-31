//! What is deleted and made again starts without the access the old one had (issue #1458), against real PostgreSQL.
//!
//! The closest tests are `a_new_field_with_the_name_of_a_deleted_one_has_no_preset` in `presets_upkeep.rs`, whose role may use every field,
//! and `collections_and_fields_change_the_tables` in `schema.rs`, which has no roles and is near 50 lines.

mod collections_common;
mod presets_common;

use collections_common::titled;
use headla_core::{ApiError, Caller, Field, FieldType, Grant, Key, Query};
use headla_testkit::{with_env, Env, EDITOR_PW};
use presets_common::{allow, limit};
use serde_json::{json, Value};

const READ: (&str, &str) = ("notes", "select");

/// The collection `notes` with one note, which has a title.
async fn notes(env: &Env) -> Key {
    let sys = Caller::system(None);
    let made = env
        .services
        .schema
        .create_collection(titled("notes", "number"), &sys);
    made.await.unwrap();
    let note = json!({"title": "N"});
    env.services
        .items
        .create("notes", &note, &sys)
        .await
        .unwrap()
}

/// Make the text field `extra` of the notes, filled in on every note.
async fn add_extra(env: &Env) {
    let mut extra = Field::new("extra", FieldType::String);
    extra.default_value = json!("secret");
    let sys = Caller::system(None);
    env.services
        .schema
        .create_field("notes", extra, &sys)
        .await
        .unwrap();
}

/// Delete the field `extra` of the notes and make it again.
async fn make_extra_again(env: &Env) {
    let sys = Caller::system(None);
    let gone = env.services.schema.delete_field("notes", "extra", &sys);
    gone.await.unwrap();
    add_extra(env).await;
}

async fn editor(env: &Env) -> Caller {
    env.caller("editor@example.com", EDITOR_PW).await.unwrap()
}

/// The note `id` as the editor reads it.
async fn seen(env: &Env, id: Key) -> Value {
    let (who, q) = (editor(env).await, Query::default());
    let item = env.services.items.get("notes", id, &q, &who);
    item.await.unwrap()
}

/// The grants on the notes, as the services show them.
async fn grants(env: &Env) -> Vec<Grant> {
    let all = env.services.roles.grants(&Caller::system(None)).await;
    let mut all = all.unwrap();
    all.retain(|g| g.collection == "notes");
    all
}

#[tokio::test]
async fn a_field_made_again_is_not_on_the_list_of_a_grant() {
    with_env(true, |env| async move {
        let id = notes(&env).await;
        add_extra(&env).await;
        limit(&env, "editor", READ, Some(&["title", "extra"])).await;
        let before = json!({"id": id, "title": "N", "extra": "secret"});
        assert_eq!(seen(&env, id).await, before);
        make_extra_again(&env).await;
        assert_eq!(seen(&env, id).await, json!({"id": id, "title": "N"}));
        // The grant can be sent back as it is read: it names only fields that exist.
        let (schema, sys) = (&env.services.schema, Caller::system(None));
        let gone = schema.delete_field("notes", "extra", &sys);
        gone.await.unwrap();
        let columns = grants(&env).await[0].columns.clone().unwrap();
        assert_eq!(columns, ["title"]);
        let listed: Vec<&str> = columns.iter().map(String::as_str).collect();
        limit(&env, "editor", READ, Some(&listed)).await;
    })
    .await;
}

#[tokio::test]
async fn a_grant_that_listed_only_a_deleted_field_allows_no_field() {
    with_env(true, |env| async move {
        let id = notes(&env).await;
        add_extra(&env).await;
        limit(&env, "editor", READ, Some(&["extra"])).await;
        limit(&env, "editor", ("notes", "update"), Some(&["extra"])).await;
        make_extra_again(&env).await;
        // The key can always be read.
        assert_eq!(seen(&env, id).await, json!({"id": id}));
        let who = editor(&env).await;
        for field in ["title", "extra"] {
            let change = json!({field: "Mine"});
            let items = &env.services.items;
            let refused = items.update("notes", id, &change, &who).await;
            assert_eq!(refused.map_err(|e| e.status()), Err(400), "{field}");
        }
        let lists: Vec<_> = grants(&env).await.into_iter().map(|g| g.columns).collect();
        assert_eq!(lists, [Some(vec![]), Some(vec![])]);
    })
    .await;
}

#[tokio::test]
async fn a_collection_made_again_is_open_to_administrators_only() {
    with_env(true, |env| async move {
        let id = notes(&env).await;
        allow(&env, "editor", &["notes"]).await;
        limit(&env, "anon", READ, None).await;
        assert_eq!(seen(&env, id).await["title"], "N");
        let sys = Caller::system(None);
        let gone = env.services.schema.delete_collection("notes", &sys);
        gone.await.unwrap();
        assert_eq!(grants(&env).await, []);
        let id = notes(&env).await;
        let (items, q) = (&env.services.items, Query::default());
        for who in [editor(&env).await, Caller::anon()] {
            let refused = items.get("notes", id, &q, &who).await;
            assert!(matches!(refused, Err(ApiError::Forbidden)), "{refused:?}");
        }
        assert_eq!(
            items.get("notes", id, &q, &sys).await.unwrap()["title"],
            "N"
        );
    })
    .await;
}
