//! Presets of grants (issue #1172) against real PostgreSQL, one test for each way an item is written.
//!
//! The closest tests are those of `items.rs`, `relation_fields.rs` and `calculated_fields.rs`, which write the same items under grants
//! without presets; a preset planted in them would change what they say, and two of the files are near 300 lines. The items and links
//! that a relation field writes are in `presets_links.rs`.

mod collections_common;
mod presets_common;

use collections_common::collection_of;
use headla_core::demo::EDITOR_ROLE_ID;
use headla_core::{ApiError, Caller, Field, FieldType, Key};
use headla_testkit::{with_env, Env, AUTHOR_PW, EDITOR_PW};
use presets_common::{allow, archived, article, limit, plant, read};
use serde_json::{json, Value};

async fn editor(env: &Env) -> Caller {
    env.caller("editor@example.com", EDITOR_PW).await.unwrap()
}

#[tokio::test]
async fn a_created_item_has_the_preset() {
    with_env(true, |env| async move {
        let editor = editor(&env).await;
        limit(&env, "editor", ("articles", "insert"), Some(&["title"])).await;
        plant(&env, "editor", ("articles", "insert"), archived()).await;
        let items = &env.services.items;
        let id = items
            .create("articles", &json!({"title": "A"}), &editor)
            .await
            .unwrap();
        assert_eq!(article(&env, id).await, (json!("archived"), json!("A")));
        // The same person still may not send the field.
        let sent = json!({"title": "B", "status": "archived"});
        let refused = items.create("articles", &sent, &editor).await;
        assert!(matches!(refused, Err(ApiError::ForbiddenBecause(_))));
        // Who holds no such grant gets the default.
        let sys = Caller::system(None);
        let id = items
            .create("articles", &json!({"title": "C"}), &sys)
            .await
            .unwrap();
        assert_eq!(article(&env, id).await, (json!("draft"), json!("C")));
    })
    .await;
}

#[tokio::test]
async fn a_changed_item_has_the_preset() {
    with_env(true, |env| async move {
        let editor = editor(&env).await;
        limit(&env, "editor", ("articles", "update"), Some(&["title"])).await;
        plant(&env, "editor", ("articles", "update"), archived()).await;
        let items = &env.services.items;
        let id = Key::Number(1);
        items
            .update("articles", id, &json!({"title": "A"}), &editor)
            .await
            .unwrap();
        assert_eq!(article(&env, id).await, (json!("archived"), json!("A")));
        let refused = items
            .update("articles", id, &json!({"status": "draft"}), &editor)
            .await;
        assert!(matches!(refused, Err(ApiError::ForbiddenBecause(_))));
    })
    .await;
}

/// A collection `log` of a text, an `owner` and a time `at`, which the editor's presets fill with the two variables on create
/// and on update; `made_at` and `changed_at` are the times Headla writes itself. With `ruled` it also has a calculated field, so
/// its writes take the path of the form rules.
async fn log_collection(env: &Env, ruled: bool) {
    let sys = Caller::system(None);
    let mut new = collection_of("log", "number", "text", false);
    let time = |name: &str, kind: Option<&str>| {
        let mut f = Field::new(name, FieldType::DateTime);
        f.kind = kind.map(String::from);
        f
    };
    new.fields.extend([
        Field::new("owner", FieldType::String),
        time("at", None),
        time("made_at", Some("date-created")),
        time("changed_at", Some("date-updated")),
    ]);
    if ruled {
        let mut shout = Field::new("copy", FieldType::String);
        shout.formula = Some("owner".into());
        new.fields.push(shout);
    }
    let schema = &env.services.schema;
    schema.create_collection(new, &sys).await.unwrap();
    allow(env, "editor", &["log"]).await;
    let presets = json!({"owner": {"_fn": "auth.uid"}, "at": {"_fn": "now"}});
    for privilege in ["insert", "update"] {
        plant(env, "editor", ("log", privilege), presets.clone()).await;
    }
}

/// An item the system made without presets and the editor then changes, and one the editor makes.
async fn logged(env: &Env, who: &Caller) -> [Value; 2] {
    let items = &env.services.items;
    let sys = Caller::system(None);
    let changed = items
        .create("log", &json!({"text": "a"}), &sys)
        .await
        .unwrap();
    let before = read(env, "log", changed, "owner,at").await;
    assert_eq!(before, json!({"owner": null, "at": null}));
    let change = json!({"text": "b"});
    items.update("log", changed, &change, who).await.unwrap();
    let made = items
        .create("log", &json!({"text": "c"}), who)
        .await
        .unwrap();
    [
        read(env, "log", changed, "*").await,
        read(env, "log", made, "*").await,
    ]
}

#[tokio::test]
async fn a_preset_of_the_signed_in_person_stores_their_id() {
    for ruled in [false, true] {
        with_env(true, |env| async move {
            log_collection(&env, ruled).await;
            let editor = editor(&env).await;
            let id = json!(editor.user);
            for item in logged(&env, &editor).await {
                assert_eq!(item["owner"], id, "ruled: {ruled}");
                // The formula reads the person that the preset stands for.
                assert_eq!(item["copy"], if ruled { id.clone() } else { Value::Null });
            }
            // A write with an API token is recorded under the person who made it.
            let token = Caller {
                token: Some("t1".into()),
                token_person: editor.user.clone(),
                roles: vec![EDITOR_ROLE_ID.into()],
                ..Caller::anon()
            };
            for item in logged(&env, &token).await {
                assert_eq!(item["owner"], id, "ruled: {ruled}");
            }
        })
        .await;
    }
}

#[tokio::test]
async fn a_preset_of_now_stores_the_time_of_the_write() {
    for ruled in [false, true] {
        with_env(true, |env| async move {
            log_collection(&env, ruled).await;
            let editor = editor(&env).await;
            // The same moment, to the microsecond, as the time Headla writes itself in that transaction.
            let [changed, made] = logged(&env, &editor).await;
            assert!(changed["at"].is_string(), "{changed}");
            assert_eq!(changed["at"], changed["changed_at"], "ruled: {ruled}");
            assert_eq!(made["at"], made["made_at"], "ruled: {ruled}");
        })
        .await;
    }
}

#[tokio::test]
async fn a_preset_that_breaks_the_check_rule_is_refused_by_the_database() {
    with_env(true, |env| async move {
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let items = &env.services.items;
        let sent = json!({"title": "A"});
        // The author may only save articles of the author 1, who they are.
        plant(&env, "author", ("articles", "insert"), json!({"author": 2})).await;
        let refused = items.create("articles", &sent, &author).await;
        assert!(
            matches!(&refused, Err(ApiError::ForbiddenBecause(m)) if m.contains("row policies")),
            "{refused:?}"
        );
        plant(&env, "author", ("articles", "insert"), json!({"author": 1})).await;
        assert!(items.create("articles", &sent, &author).await.is_ok());
        plant(&env, "author", ("articles", "update"), json!({"author": 2})).await;
        let id = Key::Number(1);
        let refused = items.update("articles", id, &sent, &author).await;
        assert!(matches!(refused, Err(ApiError::ForbiddenBecause(_))));
        assert_ne!(article(&env, id).await.1, json!("A"));
    })
    .await;
}
