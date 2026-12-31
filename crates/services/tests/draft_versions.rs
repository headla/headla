//! What is published is what the person who publishes has seen (issue #1853), against PostgreSQL: a publish that is refused writes nothing, and a
//! save of the draft at the same moment is never lost.
//!
//! The closest tests are `a_draft_changes_nothing_until_it_is_published_and_publishing_is_a_new_version` in `revision_drafts.rs` and
//! `a_scheduled_change_waits_for_its_time_runs_once_and_publishes_a_draft_or_sets_fields` in `revision_schedules.rs`. They cannot be extended:
//! one person saves and publishes there, one after the other, and each is at the length limit of a function.

mod presets_common;
mod revision_helpers;

use headla_core::items::revisions::{Draft, NewSchedule, DRAFT_CHANGED};
use headla_core::{ApiError, Caller, Field, FieldType, ANON_ROLE};
use headla_testkit::wait::{beside, wait_for_lock_waiters, LOCKS};
use headla_testkit::{with_env, Env};
use presets_common::{archived, limit, plant};
use revision_helpers::{admin_and_editor, at, make_due, publish_of, title_of, ITEM};
use serde_json::json;

async fn save(env: &Env, who: &Caller, title: &str) -> Draft {
    let (revisions, data) = (&env.services.revisions, json!({ "title": title }));
    let saved = revisions.save_draft("articles", ITEM, &data, who);
    saved.await.unwrap()
}

/// The title in the draft now.
async fn drafted(env: &Env, who: &Caller) -> Option<String> {
    let draft = env.services.revisions.draft("articles", ITEM, who).await;
    let title = draft.unwrap().map(|d| d.data["title"].clone());
    title.and_then(|t| t.as_str().map(String::from))
}

/// A field of the articles that Headla works out, so a change of an article runs as a batch.
async fn calculated(env: &Env) {
    let mut field = Field::new("shout", FieldType::String);
    field.formula = Some("title + '!'".into());
    let sys = Caller::system(None);
    let made = env.services.schema.create_field("articles", field, &sys);
    made.await.unwrap();
}

const SAVED_AGAIN: &str =
    r#"UPDATE headla_drafts SET data = '{"title": "Later"}', version = DEFAULT"#;

#[tokio::test]
async fn a_draft_that_is_saved_while_it_is_published_is_kept_and_nothing_is_written() {
    // An ordinary change, and one that runs as a batch.
    for by_batch in [false, true] {
        with_env(true, |env| async move {
            let (admin, _) = admin_and_editor(&env).await;
            if by_batch {
                calculated(&env).await;
            }
            let revisions = &env.services.revisions;
            let live = title_of(&env, &admin).await;
            let seen = save(&env, &admin, "Seen").await.version;
            let versions = async || {
                let all = revisions.list("articles", ITEM, (50, 0), &admin).await;
                all.unwrap().len()
            };
            let before = versions().await;
            let publish = revisions.publish_draft("articles", ITEM, seen, &admin);
            let refused = beside(&env.db.pool, SAVED_AGAIN, publish).await;
            assert_eq!(refused, Err(ApiError::conflict(DRAFT_CHANGED)));
            assert_eq!(title_of(&env, &admin).await, live);
            assert_eq!(versions().await, before);
            assert_eq!(drafted(&env, &admin).await.as_deref(), Some("Later"));
            assert_eq!(env.publish_draft("articles", ITEM, &admin).await, Ok(()));
            assert_eq!(title_of(&env, &admin).await, "Later");
            assert_eq!(drafted(&env, &admin).await, None);
        })
        .await;
    }
}

#[tokio::test]
async fn a_draft_that_is_saved_just_after_its_publish_waits_in_a_new_draft() {
    with_env(true, |env| async move {
        let (admin, editor) = admin_and_editor(&env).await;
        let revisions = &env.services.revisions;
        let seen = save(&env, &admin, "Seen").await.version;
        // Every change writes this row last, so the publish has taken the draft and is not committed while it is held.
        let mut held = env.db.pool.begin().await.unwrap();
        sqlx::query("SELECT id FROM headla_settings WHERE id = 1 FOR UPDATE")
            .execute(&mut *held)
            .await
            .unwrap();
        let publish = revisions.publish_draft("articles", ITEM, seen, &admin);
        let published = tokio::sync::Notify::new();
        let after = async {
            published.notified().await;
            save(&env, &editor, "Later").await
        };
        let release = async {
            wait_for_lock_waiters(&mut held, 1, LOCKS).await;
            published.notify_one();
            wait_for_lock_waiters(&mut held, 2, LOCKS).await;
            held.commit().await.unwrap();
        };
        let (done, later, ()) = tokio::join!(publish, after, release);
        assert_eq!(done, Ok(()));
        assert_eq!(title_of(&env, &admin).await, "Seen");
        assert_eq!(drafted(&env, &admin).await.as_deref(), Some("Later"));
        assert!(later.version > seen, "{} {seen}", later.version);
    })
    .await;
}

/// Somebody like `other` whose one role may read and change the title of an article, and has no preset.
async fn titles_only(env: &Env, other: &Caller) -> Caller {
    let roles = &env.services.roles;
    let role = roles.create("Titles", "", &Caller::system(None)).await;
    let role = role.unwrap();
    for (privilege, columns) in [("select", &["id", "title"][..]), ("update", &["title"])] {
        limit(env, &role, ("articles", privilege), Some(columns)).await;
    }
    Caller {
        roles: vec![role],
        held: vec![],
        ..other.clone()
    }
}

// Closest test: `a_saved_draft_has_the_preset` in `presets_saved.rs`, about the values; that file is at the length limit.
#[tokio::test]
async fn a_save_names_a_field_a_preset_filled_in_only_to_who_may_read_it() {
    with_env(true, |env| async move {
        let update = ("articles", "update");
        limit(&env, "editor", update, Some(&["title"])).await;
        plant(&env, "editor", update, archived()).await;
        let (admin, editor) = admin_and_editor(&env).await;
        let read = save(&env, &editor, "Read").await;
        assert_eq!(
            (&read.presets[..], read.hidden),
            (&["status".to_string()][..], false)
        );
        for role in ["editor", ANON_ROLE] {
            let readable = Some(&["id", "title"][..]);
            limit(&env, role, ("articles", "select"), readable).await;
        }
        let hidden = save(&env, &editor, "Hidden").await;
        assert_eq!(hidden.data, json!({"title": "Hidden"}));
        assert_eq!(hidden.presets, Vec::<String>::new());
        // Issue #1884: they are told that the draft holds more, and who may read all of it is told nothing.
        let revisions = &env.services.revisions;
        let shown = async |who| {
            revisions
                .draft("articles", ITEM, who)
                .await
                .unwrap()
                .unwrap()
        };
        assert!(hidden.hidden && shown(&editor).await.hidden);
        assert!(!shown(&admin).await.hidden);
        // Issue #1957: a publish by somebody without that preset leaves the status as it is, so they are told of it only once it was sent.
        let second = titles_only(&env, &editor).await;
        assert_eq!(shown(&second).await.data, json!({"title": "Hidden"}));
        assert!(!shown(&second).await.hidden);
        let status = json!({"status": "draft"});
        let sent = revisions.save_draft("articles", ITEM, &status, &admin);
        sent.await.unwrap();
        assert!(shown(&second).await.hidden);
    })
    .await;
}

// Closest test: the one above, about a preset whose value the draft holds; it is at the length limit of a function.
#[tokio::test]
async fn a_draft_warns_of_a_hidden_field_that_only_the_presets_of_its_reader_change() {
    with_env(true, |env| async move {
        let on = [("articles", "select"), ("articles", "update")];
        let columns = [&["id", "title"][..], &["title"]];
        for (role, (on, columns)) in [
            ("editor", (on[0], columns[0])),
            (ANON_ROLE, (on[0], columns[0])),
            ("editor", (on[1], columns[1])),
        ] {
            limit(&env, role, on, Some(columns)).await;
        }
        let (admin, editor) = admin_and_editor(&env).await;
        let second = titles_only(&env, &editor).await;
        // The administrator has no presets, so the draft holds the title and names none.
        assert_eq!(
            save(&env, &admin, "Plain").await.presets,
            Vec::<String>::new()
        );
        let warned = async |who| {
            let draft = env.services.revisions.draft("articles", ITEM, who).await;
            let draft = draft.unwrap().unwrap();
            assert_eq!(draft.data, json!({"title": "Plain"}));
            draft.hidden
        };
        assert!(!warned(&editor).await);
        // A fixed value, and the time of the publish, which no draft ever holds.
        for preset in [archived(), json!({"published_on": {"_fn": "now"}})] {
            plant(&env, "editor", on[1], preset.clone()).await;
            assert!(warned(&editor).await, "{preset}");
            assert!(!warned(&second).await && !warned(&admin).await, "{preset}");
        }
        assert!(save(&env, &editor, "Plain").await.hidden);
        // One that they may read is no secret.
        plant(&env, "editor", on[1], json!({"title": "Preset"})).await;
        assert!(!warned(&editor).await);
    })
    .await;
}

/// How the newest schedule ended once its time has come.
async fn ran(env: &Env, who: &Caller) -> (String, Option<String>) {
    make_due(env).await;
    let revisions = &env.services.revisions;
    assert_eq!(revisions.run_due().await, Ok(1));
    let all = revisions.schedules("articles", ITEM, who).await.unwrap();
    let newest = all.into_iter().max_by_key(|s| s.id).unwrap();
    (newest.state, newest.error)
}

#[tokio::test]
async fn a_scheduled_publish_ends_as_failed_when_the_draft_is_another_one_by_then() {
    with_env(true, |env| async move {
        let (admin, editor) = admin_and_editor(&env).await;
        let revisions = &env.services.revisions;
        let set = async |new: &NewSchedule| {
            let set = revisions.schedule("articles", ITEM, new, &admin).await;
            set.map(|s| s.draft_version)
        };
        let failed = || {
            let reason = "The draft was changed after this was scheduled.";
            ("failed".to_string(), Some(reason.to_string()))
        };
        let live = title_of(&env, &admin).await;
        let old = save(&env, &editor, "Old").await;
        let seen = save(&env, &editor, "Seen").await;
        let unnamed = set(&at("publish", None)).await.unwrap_err();
        assert_eq!(unnamed.field_errors()[0].field, "draft_version");
        let changed = Err(ApiError::conflict(DRAFT_CHANGED));
        assert_eq!(set(&publish_of(&old)).await, changed);

        assert_eq!(set(&publish_of(&seen)).await, Ok(Some(seen.version)));
        let now = save(&env, &editor, "Never seen").await;
        assert_eq!(ran(&env, &admin).await, failed());
        assert_eq!(title_of(&env, &admin).await, live);
        let kept = drafted(&env, &admin).await;
        assert_eq!(kept.as_deref(), Some("Never seen"));

        // One that is changed in the very moment it is published fails for the same reason.
        set(&publish_of(&now)).await.unwrap();
        let run = beside(&env.db.pool, SAVED_AGAIN, ran(&env, &admin));
        assert_eq!(run.await, failed());
        assert_eq!(title_of(&env, &admin).await, live);

        // One from before the versions were kept is for none of them.
        let now = revisions.draft("articles", ITEM, &admin).await.unwrap();
        set(&publish_of(&now.unwrap())).await.unwrap();
        let forgotten = "UPDATE headla_schedules SET draft_version = NULL WHERE state = 'pending'";
        sqlx::query(forgotten).execute(&env.db.pool).await.unwrap();
        assert_eq!(ran(&env, &admin).await, failed());

        // Any other refusal keeps its own reason.
        let now = save(&env, &admin, "Refused").await;
        let new = publish_of(&now);
        let set = revisions.schedule("articles", ITEM, &new, &editor).await;
        set.unwrap();
        let roles = &env.services.roles;
        let deny = roles.set_grant("editor", "articles", "update", Some("deny"), None, &admin);
        deny.await.unwrap();
        let (state, reason) = ran(&env, &admin).await;
        assert_eq!(state, "failed");
        assert_eq!(reason, Some(ApiError::Forbidden.public_message()));
    })
    .await;
}
