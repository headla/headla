//! Drafts of items against PostgreSQL (issue #26): a draft changes nothing until it is published, publishing is a new version, a draft holds plain
//! fields a person may write, and it can be thrown away. What was saved for a field that was deleted since is refused without its name.

mod presets_common;
mod revision_helpers;

use headla_core::items::revisions::Kept;
use headla_core::time::utc_of;
use headla_core::{ApiError, ApiResult, Caller, Field, FieldType, Key};
use headla_services::files::Upload;
use headla_testkit::{with_env, Env, ADMIN_PW};
use presets_common::{allow, limit};
use revision_helpers::{admin_and_editor, at, make_due, title_of, ITEM};
use serde_json::json;

#[tokio::test]
async fn a_draft_changes_nothing_until_it_is_published_and_publishing_is_a_new_version() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let revisions = &env.services.revisions;
        let live = title_of(&env, &admin).await;
        let before = revisions
            .list("articles", ITEM, (50, 0), &admin)
            .await
            .unwrap()
            .len();
        revisions
            .save_draft("articles", ITEM, &json!({"title": "Draft title"}), &admin)
            .await
            .unwrap();
        let merged = revisions
            .save_draft("articles", ITEM, &json!({"views": 77}), &admin)
            .await
            .unwrap();
        assert_eq!(
            merged.data,
            json!({"title": "Draft title", "views": 77}),
            "fields of an earlier save stay"
        );
        assert_eq!(title_of(&env, &admin).await, live, "the item is as it was");
        assert_eq!(
            revisions
                .list("articles", ITEM, (50, 0), &admin)
                .await
                .unwrap()
                .len(),
            before,
            "a draft is not a version"
        );
        env.publish_draft("articles", ITEM, &admin).await.unwrap();
        assert_eq!(title_of(&env, &admin).await, "Draft title");
        assert!(revisions
            .draft("articles", ITEM, &admin)
            .await
            .unwrap()
            .is_none());
        assert_eq!(
            revisions
                .list("articles", ITEM, (50, 0), &admin)
                .await
                .unwrap()
                .len(),
            before + 1
        );
        assert!(matches!(
            env.publish_draft("articles", ITEM, &admin).await,
            Err(ApiError::NotFound(_))
        ));
    })
    .await;
}

#[tokio::test]
async fn a_draft_holds_plain_fields_a_person_may_write_and_can_be_thrown_away() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let revisions = &env.services.revisions;
        for bad in [
            json!({"nope": 1}),
            json!({"date_created": "2020-01-01"}),
            json!({"author": {"name": "New"}}),
            json!({}),
            json!({"views": "many"}),
            json!([1]),
        ] {
            let refused = revisions.save_draft("articles", ITEM, &bad, &admin).await;
            assert!(refused.is_err(), "{bad} was accepted");
        }
        let visitor = revisions
            .save_draft("articles", ITEM, &json!({"views": 1}), &Caller::anon())
            .await;
        assert!(matches!(visitor, Err(ApiError::Forbidden)));
        revisions
            .save_draft("articles", ITEM, &json!({"views": 5}), &admin)
            .await
            .unwrap();
        revisions
            .discard_draft("articles", ITEM, &admin)
            .await
            .unwrap();
        assert!(revisions
            .draft("articles", ITEM, &admin)
            .await
            .unwrap()
            .is_none());
        assert!(matches!(
            revisions.discard_draft("articles", ITEM, &admin).await,
            Err(ApiError::NotFound(_))
        ));
    })
    .await;
}

// Closest test: `a_draft_changes_nothing_until_it_is_published_and_publishing_is_a_new_version` above, about values that are sent as they are kept;
// it is at the length limit, and these need two fields of their own (issue #1936).
#[tokio::test]
async fn a_draft_holds_each_value_as_its_publish_makes_it_live() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (services, sys) = (&env.services, Caller::system(None));
        for (name, kind) in [
            ("opens", FieldType::DateTime),
            ("open", FieldType::Boolean),
            ("closed", FieldType::Boolean),
        ] {
            let made = services
                .schema
                .create_field("articles", Field::new(name, kind), &sys);
            made.await.unwrap();
        }
        let sent = json!({"opens": "2026-01-31T09:30:00+06:30", "open": "1", "closed": null, "views": 3.0});
        let kept = json!({"opens": "2026-01-31T03:00:00Z", "open": true, "closed": null, "views": 3});
        let revisions = &services.revisions;
        let saved = revisions.save_draft("articles", ITEM, &sent, &admin).await;
        assert_eq!(saved.unwrap().data, kept);
        env.publish_draft("articles", ITEM, &admin).await.unwrap();
        let live = services
            .items
            .get("articles", ITEM, &headla_core::Query::default(), &admin)
            .await
            .unwrap();
        for field in ["open", "closed", "views"] {
            assert_eq!(live[field], kept[field], "{field}");
        }
        let opens = live["opens"].as_str().unwrap_or_default();
        assert_eq!(utc_of(opens), utc_of("2026-01-31T03:00:00Z"), "{opens}");
    })
    .await;
}

/// `done` is refused in general words, and only the log is told of the field `codename`.
fn is_refused_without_the_field(done: ApiResult<()>, what: &str) {
    let refused = done.unwrap_err();
    let reason = refused.unseen_reason().unwrap_or_default();
    assert!(reason.contains("\"codename\""), "{what}: {reason}");
    let told = (refused.status(), refused.code(), refused.public_message());
    assert_eq!(told, (400, "INVALID_BODY", NO_FIELD.to_string()), "{what}");
}

const NO_FIELD: &str =
    "This item can't be saved: a saved value belongs to a field that was changed or deleted since. Ask an administrator.";

/// An administrator writes the new field `codename` of the article, saves it in a draft and has it set later; the version that holds it.
async fn codename_is_saved(env: &Env, admin: &Caller) -> i32 {
    let (services, sys) = (&env.services, Caller::system(None));
    let field = Field::new("codename", FieldType::String);
    let made = services.schema.create_field("articles", field, &sys);
    made.await.unwrap();
    let (revisions, data) = (&services.revisions, json!({"codename": "Falcon"}));
    let written = services.items.update("articles", ITEM, &data, admin);
    written.await.unwrap();
    let saved = revisions.save_draft("articles", ITEM, &data, admin);
    saved.await.unwrap();
    let later = at("change", Some(data));
    let set = revisions.schedule("articles", ITEM, &later, admin);
    set.await.unwrap();
    let newest = revisions.list("articles", ITEM, (1, 0), admin).await;
    newest.unwrap()[0].version
}

// Issue #1524. Closest test: `a_saved_link_in_a_field_the_caller_may_not_read_is_refused_without_its_name_and_key` in
// `links_the_caller_may_read.rs`, about a link field that is still there; that file would be over 300 lines with this one.
#[tokio::test]
async fn what_was_saved_for_a_deleted_field_is_refused_without_the_name_of_the_field() {
    with_env(true, |env| async move {
        let (admin, editor) = admin_and_editor(&env).await;
        let revisions = &env.services.revisions;
        let version = codename_is_saved(&env, &admin).await;
        let sys = Caller::system(None);
        let gone = env
            .services
            .schema
            .delete_field("articles", "codename", &sys);
        gone.await.unwrap();
        for who in [&editor, &admin] {
            // Both may read every field that is left, so nothing of the draft is kept from them (issue #1957).
            let draft = revisions.draft("articles", ITEM, who).await;
            let draft = draft.unwrap().unwrap();
            assert_eq!((draft.data, draft.hidden), (json!({}), false));
            let published = env.publish_draft("articles", ITEM, who).await;
            is_refused_without_the_field(published, "a draft");
            let restored = revisions.restore("articles", ITEM, version, who).await;
            assert_eq!(restored, Ok(()), "a version goes back without the field");
        }
        make_due(&env).await;
        assert_eq!(revisions.run_due().await.unwrap(), 1);
        let run = revisions.schedules("articles", ITEM, &editor).await;
        let run = run.unwrap().remove(0);
        assert_eq!(
            (run.state.as_str(), run.error.as_deref()),
            ("failed", Some(NO_FIELD))
        );
        // Who sends the field names it themselves.
        let sent = json!({"codename": "Falcon"});
        let sent = env.services.items.update("articles", ITEM, &sent, &editor);
        let said = sent.await.unwrap_err().public_message();
        assert!(said.contains("\"codename\""), "{said}");
    })
    .await;
}

/// The draft of file `key` holds its type: an editor who may change every field of the files and not read this one is refused without its name
/// (issue #1524).
async fn a_fact_is_not_named_to_who_may_not_read_it(env: &Env, key: Key) {
    let (_, editor) = admin_and_editor(env).await;
    allow(env, "editor", &["files"]).await;
    limit(env, "editor", ("files", "select"), Some(&["id", "title"])).await;
    let refused = env.publish_draft("files", key, &editor).await;
    let refused = refused.unwrap_err();
    assert_eq!((refused.status(), refused.field_errors().len()), (400, 0));
    let said = refused.public_message();
    assert!(!said.contains("type"), "{said}");
    let reason = refused.unseen_reason().unwrap_or_default();
    assert!(reason.contains("\"type\""), "{reason}");
}

// A new test: the two above change an article, which has no field that only Headla knows; a file has (issue #1470).
#[tokio::test]
async fn a_file_keeps_its_facts_and_a_clean_name_through_drafts_and_older_versions() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let (files, revisions) = (&env.services.files, &env.services.revisions);
        let up = Upload {
            filename: "first.txt".into(),
            bytes: b"plain words".to_vec(),
            ..Upload::default()
        };
        let id = files.upload(up, &admin).await.unwrap()["id"]
            .as_i64()
            .unwrap();
        let key = Key::from(id);
        for bad in [json!({"type": "text/html"}), json!({"filename": null})] {
            let refused = revisions.save_draft("files", key, &bad, &admin).await;
            assert_eq!(refused.unwrap_err().status(), 400, "{bad}");
        }
        // A draft and a version from before a file had rules of its own: written past the service, as `/items/files` did.
        let old = Kept {
            fields: json!({"filename": "a/<b>.bat"}),
            presets: vec![],
        };
        let store = &env.repos.revisions;
        store.put_draft("files", key, &old, None).await.unwrap();
        env.publish_draft("files", key, &admin).await.unwrap();
        // The published name fits the bytes too (issue #1494).
        let name = &files.get(id, &admin).await.unwrap()["filename"];
        assert_eq!(name, "b.bat.txt");
        let old = Kept {
            fields: json!({"type": "text/html"}),
            presets: vec![],
        };
        store.put_draft("files", key, &old, None).await.unwrap();
        let refused = env.publish_draft("files", key, &admin).await;
        assert_eq!(refused.unwrap_err().status(), 400);
        a_fact_is_not_named_to_who_may_not_read_it(&env, key).await;
        let raw = json!({"type": "text/html", "filename": "x/<y>.txt"});
        let items = &env.services.items;
        items.update("files", key, &raw, &admin).await.unwrap();
        let wrong = revisions.list("files", key, (1, 0), &admin).await.unwrap()[0].version;
        let right = json!({"type": "text/plain", "filename": "z.txt"});
        items.update("files", key, &right, &admin).await.unwrap();
        let now = files.restore(id, wrong, &admin).await.unwrap();
        assert_eq!(
            (&now["type"], &now["filename"]),
            (&json!("text/plain"), &json!("y.txt"))
        );
    })
    .await;
}
