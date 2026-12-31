//! Presets of grants (issue #1172) in what is written later (a draft, a scheduled change), and when the grant itself is changed
//! or a field is renamed (issue #1358).
//!
//! The closest tests are those of `revision_drafts.rs` and `revision_schedules.rs`, made by people who may write every field; here the
//! presets fill fields that the person may not write.

mod presets_common;
mod revision_helpers;

use headla_core::demo::AUTHOR_ROLE_ID;
use headla_core::items::revisions::NewSchedule;
use headla_core::model::rename::Change;
use headla_core::{ApiError, Caller, Key, ANON_ROLE};
use headla_services::RenameRequest;
use headla_testkit::{with_env, Env, ADMIN_PW, EDITOR_PW};
use presets_common::{archived, article, limit, plant, read};
use revision_helpers::ITEM;
use serde_json::json;

/// The editor, who may change only the title of an article and whose changes fill in the status, and an administrator.
async fn people(env: &Env) -> (Caller, Caller) {
    limit(env, "editor", ("articles", "update"), Some(&["title"])).await;
    let mut presets = archived();
    presets["published_on"] = json!({"_fn": "now"});
    plant(env, "editor", ("articles", "update"), presets).await;
    let editor = env.caller("editor@example.com", EDITOR_PW).await.unwrap();
    let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
    (editor, admin)
}

/// Let the editor read only `columns` of an article, also through the public role, whose grants everyone holds.
async fn may_read_only(env: &Env, columns: &[&str]) {
    for role in ["editor", ANON_ROLE] {
        limit(env, role, ("articles", "select"), Some(columns)).await;
    }
}

/// The title set for a day in 2030.
fn later() -> NewSchedule {
    NewSchedule {
        run_at: "2030-06-01T00:00:00Z".into(),
        action: "change".into(),
        changes: Some(json!({"title": "Later"})),
        draft_version: None,
    }
}

/// The item was written now: with the new title, the status of the preset and, as its date, the time of that write.
async fn is_written(env: &Env) {
    let item = read(env, "articles", ITEM, "published_on,date_updated").await;
    assert_eq!(item["published_on"], item["date_updated"], "{item}");
    assert!(item["published_on"].is_string(), "{item}");
    let expected = (json!("archived"), json!("Later"));
    assert_eq!(article(env, ITEM).await, expected);
}

#[tokio::test]
async fn a_saved_draft_has_the_preset() {
    with_env(true, |env| async move {
        let (editor, admin) = people(&env).await;
        let revisions = &env.services.revisions;
        let title = json!({"title": "Later"});
        let empty = revisions
            .save_draft("articles", ITEM, &json!({}), &editor)
            .await;
        assert!(empty.is_err(), "a draft names a field");
        let save = revisions.save_draft("articles", ITEM, &title, &editor);
        let expected = json!({"title": "Later", "status": "archived"});
        // The time of the write is not known yet, so it is not in the draft.
        assert_eq!(save.await.unwrap().data, expected);
        // The person who saved it can publish it, although they may not write the status.
        let publish = env.publish_draft("articles", ITEM, &editor);
        publish.await.unwrap();
        is_written(&env).await;
        // A status that someone else put into the draft is not theirs to publish.
        for (who, data) in [(&editor, &title), (&admin, &json!({"status": "published"}))] {
            let save = revisions.save_draft("articles", ITEM, data, who);
            save.await.unwrap();
        }
        let refused = env.publish_draft("articles", ITEM, &editor).await;
        assert!(matches!(refused, Err(ApiError::ForbiddenBecause(_))));
    })
    .await;
}

#[tokio::test]
async fn a_scheduled_change_has_the_preset_and_runs() {
    with_env(true, |env| async move {
        let (editor, _) = people(&env).await;
        let revisions = &env.services.revisions;
        let new = later();
        let set = revisions.schedule("articles", ITEM, &new, &editor);
        let expected = json!({"title": "Later", "status": "archived"});
        assert_eq!(set.await.unwrap().changes, expected);
        may_read_only(&env, &["id", "title"]).await;
        // A preset on a field the person may not read is written, but neither answer shows its value.
        let seen = json!({"title": "Later"});
        let set = revisions.schedule("articles", ITEM, &new, &editor);
        assert_eq!(set.await.unwrap().changes, seen);
        let listed = revisions.schedules("articles", ITEM, &editor).await;
        let listed: Vec<_> = listed.unwrap().into_iter().map(|s| s.changes).collect();
        assert_eq!(listed, [seen.clone(), seen]);
        sqlx::query("UPDATE headla_schedules SET run_at = now() - interval '1 minute'")
            .execute(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(revisions.run_due().await.unwrap(), 2);
        is_written(&env).await;
    })
    .await;
}

#[tokio::test]
async fn a_changed_column_list_keeps_the_presets_of_the_grant() {
    with_env(true, |env| async move {
        let (editor, _) = people(&env).await;
        let on = ("articles", "update");
        limit(&env, "editor", on, Some(&["title", "body"])).await;
        let items = &env.services.items;
        let change = json!({"body": "x"});
        let done = items.update("articles", ITEM, &change, &editor).await;
        done.unwrap();
        assert_eq!(article(&env, ITEM).await.0, json!("archived"));
        // Nor does the grant move behind the others: of two that fill one field, the older still counts.
        plant(&env, "author", on, json!({"status": "draft"})).await;
        limit(&env, "editor", on, Some(&["title"])).await;
        let mut both = editor.clone();
        both.roles.push(AUTHOR_ROLE_ID.into());
        let change = json!({"title": "y"});
        let done = items.update("articles", ITEM, &change, &both).await;
        done.unwrap();
        let expected = (json!("archived"), json!("y"));
        assert_eq!(article(&env, ITEM).await, expected);
    })
    .await;
}

/// Save the title as a draft and as a change that is due, both by `who`, whose preset fills in the status.
async fn save_both(env: &Env, who: &Caller) {
    let revisions = &env.services.revisions;
    let title = json!({"title": "Later"});
    let draft = revisions.save_draft("articles", ITEM, &title, who).await;
    let set = revisions.schedule("articles", ITEM, &later(), who).await;
    let filled = json!({"title": "Later", "status": "archived"});
    assert_eq!(
        (draft.unwrap().data, set.unwrap().changes),
        (filled.clone(), filled)
    );
    sqlx::query("UPDATE headla_schedules SET run_at = now() - interval '1 minute'")
        .execute(&env.db.pool)
        .await
        .unwrap();
}

/// How each schedule of the item ended.
async fn ends(env: &Env, admin: &Caller) -> Vec<String> {
    let all = env.services.revisions.schedules("articles", ITEM, admin);
    all.await.unwrap().into_iter().map(|s| s.state).collect()
}

// Closest tests: `a_saved_draft_has_the_preset` and `a_scheduled_change_has_the_preset_and_runs` above, where the preset is the same when
// the change is written; each is near the length limit.
#[tokio::test]
async fn a_preset_changed_or_removed_after_the_save_is_worked_out_again() {
    // The status the preset gives by then (none: the preset is gone, so the status stays as it is).
    for (by_then, status) in [
        (json!({"status": "draft"}), "draft"),
        (json!({}), "published"),
    ] {
        with_env(true, |env| async move {
            let (editor, admin) = people(&env).await;
            let (revisions, items) = (&env.services.revisions, &env.services.items);
            let on = ("articles", "update");
            save_both(&env, &editor).await;
            plant(&env, "editor", on, by_then).await;
            let expected = (json!(status), json!("Later"));
            let as_it_was = json!({"title": "Before", "status": "published"});
            let reset = || items.update("articles", ITEM, &as_it_was, &admin);
            reset().await.unwrap();
            let publish = env.publish_draft("articles", ITEM, &editor);
            publish.await.unwrap();
            assert_eq!(article(&env, ITEM).await, expected);
            reset().await.unwrap();
            assert_eq!(revisions.run_due().await.unwrap(), 1);
            assert_eq!(ends(&env, &admin).await, ["done"]);
            assert_eq!(article(&env, ITEM).await, expected);
        })
        .await;
    }
}

// Closest test: `a_saved_draft_has_the_preset` above, where the author of the draft publishes it; it is near the length limit.
#[tokio::test]
async fn a_draft_with_a_preset_is_published_by_who_may_write_only_what_was_sent() {
    with_env(true, |env| async move {
        let (editor, admin) = people(&env).await;
        let sys = Caller::system(None);
        let role = env.services.roles.create("Titles", "", &sys).await.unwrap();
        for (privilege, columns) in [("select", None), ("update", Some(&["title"][..]))] {
            limit(&env, &role, ("articles", privilege), columns).await;
        }
        let second = Caller {
            roles: vec![role],
            held: vec![],
            ..editor.clone()
        };
        // A preset belongs to who writes: neither the second person nor an administrator has one, so the status stays as it is.
        let before = article(&env, ITEM).await.0;
        assert_ne!(before, json!("archived"));
        for who in [&second, &admin] {
            save_both(&env, &editor).await;
            let publish = env.publish_draft("articles", ITEM, who);
            publish.await.unwrap();
            let expected = (before.clone(), json!("Later"));
            assert_eq!(article(&env, ITEM).await, expected);
        }
    })
    .await;
}

// Closest test: `a_saved_draft_has_the_preset` above, where the draft holds no status before the preset fills one in.
#[tokio::test]
async fn a_preset_does_not_replace_what_was_sent_to_the_draft_before() {
    with_env(true, |env| async move {
        let (editor, admin) = people(&env).await;
        let revisions = &env.services.revisions;
        let save = |data, who| async move {
            let saved = revisions.save_draft("articles", ITEM, &data, who).await;
            saved.unwrap().data
        };
        save(json!({"status": "draft"}), &admin).await;
        let both = json!({"title": "Later", "status": "draft"});
        assert_eq!(save(json!({"title": "Later"}), &editor).await, both);
        // It was sent, so it is no preset: the editor may not publish it, and it is there when the administrator does.
        let refused = env.publish_draft("articles", ITEM, &editor).await;
        assert!(matches!(refused, Err(ApiError::ForbiddenBecause(_))));
        let publish = env.publish_draft("articles", ITEM, &admin);
        publish.await.unwrap();
        let expected = (json!("draft"), json!("Later"));
        assert_eq!(article(&env, ITEM).await, expected);
    })
    .await;
}

/// Rename `title` to `headline` and `status` to `state`, at once.
async fn rename_both(env: &Env) {
    for (old, new) in [("title", "headline"), ("status", "state")] {
        let change = Change::Field {
            collection: "articles".into(),
            old: old.into(),
            new: new.into(),
        };
        let at_once = RenameRequest { alias_days: 0 };
        let sys = Caller::system(None);
        let done = env.services.schema.rename(change, at_once, &sys).await;
        done.unwrap();
    }
}

// Closest test: `a_preset_changed_or_removed_after_the_save_is_worked_out_again` above, which changes the grant between the save and the
// write; it runs once for each preset and has no room for a rename (issue #1358).
#[tokio::test]
async fn a_draft_and_a_scheduled_change_saved_before_a_rename_are_written_after_it() {
    with_env(true, |env| async move {
        let (editor, admin) = people(&env).await;
        let (revisions, items) = (&env.services.revisions, &env.services.items);
        save_both(&env, &editor).await;
        // What the rename leaves alone: a change that is over, and the draft of another collection with a key of that name.
        sqlx::raw_sql(
            r#"INSERT INTO headla_schedules (collection, item_key, run_at, action, changes, state)
                 VALUES ('articles', '1', now(), 'change', '{"title": "Over"}', 'done');
               INSERT INTO headla_drafts (collection, item_key, data) VALUES ('authors', '1', '{"title": "Dr"}')"#,
        )
        .execute(&env.db.pool)
        .await
        .unwrap();
        rename_both(&env).await;
        let over = env.repos.revisions.schedules("articles", Key::Number(1));
        assert_eq!(over.await.unwrap()[0].changes, json!({"title": "Over"}));
        let other = env.repos.revisions.draft("authors", Key::Number(1)).await;
        assert_eq!(other.unwrap().unwrap().data, json!({"title": "Dr"}));

        let expected = json!({"headline": "Later", "state": "archived"});
        let draft = revisions.draft("articles", ITEM, &admin).await.unwrap();
        assert_eq!(draft.unwrap().data, expected);
        // The editor may not write the state: the write passes only while the saved change still knows it as a preset.
        let publish = env.publish_draft("articles", ITEM, &editor);
        publish.await.unwrap();
        assert_eq!(read(&env, "articles", ITEM, "headline,state").await, expected);

        let as_it_was = json!({"headline": "Before", "state": "published"});
        let reset = items.update("articles", ITEM, &as_it_was, &admin);
        reset.await.unwrap();
        assert_eq!(revisions.run_due().await.unwrap(), 1);
        assert_eq!(ends(&env, &admin).await, ["done"]);
        assert_eq!(read(&env, "articles", ITEM, "headline,state").await, expected);
    })
    .await;
}
