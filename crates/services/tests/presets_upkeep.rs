//! Presets of grants that stay right while others change the grant or the fields (issue #1411), against real PostgreSQL.
//!
//! The closest tests are those of `presets_saved.rs` (a grant that changes, a field that is renamed), which is at the length limit, and of
//! `presets.rs` (what a variable stores), whose person goes into a text.

mod collections_common;
mod presets_common;

use collections_common::titled;
use headla_core::{ApiError, Caller, Field, FieldType, Key};
use headla_testkit::{with_env, Env, EDITOR_PW};
use presets_common::{allow, archived, article, limit, plant, read};
use serde_json::{json, Value};

/// The presets of the grants for changing articles that have some, as the services show them.
async fn shown(env: &Env) -> Vec<Value> {
    let all = env.services.roles.grants(&Caller::system(None)).await;
    let all = all.unwrap().into_iter();
    all.filter(|g| g.collection == "articles" && g.privilege == "update")
        .filter_map(|g| g.presets.map(Value::Object))
        .collect()
}

// Closest test: `a_changed_column_list_keeps_the_presets_of_the_grant` in `presets_saved.rs`, whose service knows the presets.
#[tokio::test]
async fn new_columns_never_bring_back_presets_that_another_instance_changed() {
    with_env(true, |env| async move {
        let on = ("articles", "update");
        plant(&env, "editor", on, archived()).await;
        assert_eq!(shown(&env).await, [archived()]);
        // Another instance writes them, and this one has not heard of it yet.
        for (written, left) in [
            (json!({"status": "draft"}), vec![json!({"status": "draft"})]),
            (Value::Null, vec![]),
        ] {
            let sql = "UPDATE headla_grants SET presets = NULLIF($1::jsonb, 'null') WHERE presets IS NOT NULL";
            let done = sqlx::query(sql).bind(&written).execute(&env.db.pool).await;
            assert_eq!(done.unwrap().rows_affected(), 1);
            limit(&env, "editor", on, Some(&["title"])).await;
            assert_eq!(shown(&env).await, left);
        }
    })
    .await;
}

#[tokio::test]
async fn a_new_field_with_the_name_of_a_deleted_one_has_no_preset() {
    with_env(true, |env| async move {
        let on = ("articles", "update");
        let (schema, sys) = (&env.services.schema, Caller::system(None));
        let extra = |t| schema.create_field("articles", Field::new("extra", t), &sys);
        extra(FieldType::String).await.unwrap();
        plant(
            &env,
            "editor",
            on,
            json!({"extra": "text", "status": "archived"}),
        )
        .await;
        schema
            .delete_field("articles", "extra", &sys)
            .await
            .unwrap();
        assert_eq!(shown(&env).await, [archived()]);
        // The text of the old preset would make every change of an article fail.
        extra(FieldType::Integer).await.unwrap();
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let (id, change) = (Key::Number(1), json!({"title": "A"}));
        let done = env.services.items.update("articles", id, &change, &editor);
        done.await.unwrap();
        assert_eq!(article(&env, id).await, (json!("archived"), json!("A")));
        assert_eq!(
            read(&env, "articles", id, "extra").await["extra"],
            Value::Null
        );
    })
    .await;
}

/// `auth.uid` on a link works only when the linked items have the ids of people as their keys, as the guide says.
#[tokio::test]
async fn a_person_on_a_link_needs_an_item_whose_key_is_the_id_of_the_person() {
    with_env(true, |env| async move {
        let (schema, sys) = (&env.services.schema, Caller::system(None));
        for (name, keys) in [("profiles", "uuid4"), ("notes", "number")] {
            let made = schema.create_collection(titled(name, keys), &sys).await;
            made.unwrap();
        }
        let mut link = Field::new("profile", FieldType::M2o);
        link.related_collection = Some("profiles".into());
        schema.create_field("notes", link, &sys).await.unwrap();
        allow(&env, "editor", &["notes", "profiles"]).await;
        let me = json!({"profile": {"_fn": "auth.uid"}});
        plant(&env, "editor", ("notes", "insert"), me).await;
        let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
        let (items, note) = (&env.services.items, json!({"title": "N"}));
        let refused = items.create("notes", &note, &editor).await;
        assert!(
            matches!(&refused, Err(ApiError::InvalidForeignKey(_))),
            "{refused:?}"
        );
        let profile = json!({"id": editor.user, "title": "Me"});
        items.create("profiles", &profile, &sys).await.unwrap();
        let id = items.create("notes", &note, &editor).await.unwrap();
        let stored = read(&env, "notes", id, "profile").await;
        assert_eq!(stored["profile"], json!(editor.user));
    })
    .await;
}
