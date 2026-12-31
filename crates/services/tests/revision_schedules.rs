//! Scheduled changes of items against PostgreSQL (issue #26): a change waits for its time, runs once, publishes a draft or sets fields, runs as the
//! person who set it with their grants checked again, ends as failed with the reason when it cannot run, and can be cancelled before.

mod revision_helpers;

use headla_core::items::revisions::NewSchedule;
use headla_core::{ApiError, Caller};
use headla_testkit::{with_env, Env, ADMIN_PW, AUTHOR_PW};
use revision_helpers::{admin_and_editor, at, make_due, publish_of, ITEM};
use serde_json::json;

/// A draft and two schedules are set: nothing is due yet, and the past, a publish with no draft and nothing at all are refused.
async fn two_are_scheduled(env: &Env, admin: &Caller) {
    let revisions = &env.services.revisions;
    let near = NewSchedule {
        run_at: "2001-01-01T00:00:00Z".into(),
        action: "publish".into(),
        changes: None,
        draft_version: None,
    };
    assert!(
        revisions
            .schedule("articles", ITEM, &near, admin)
            .await
            .is_err(),
        "the past is refused"
    );
    let no_draft = revisions
        .schedule("articles", ITEM, &at("publish", None), admin)
        .await;
    assert!(
        matches!(no_draft, Err(ApiError::Conflict(_))),
        "{no_draft:?}"
    );
    let draft = revisions
        .save_draft("articles", ITEM, &json!({"title": "Goes live"}), admin)
        .await
        .unwrap();
    let publish = revisions
        .schedule("articles", ITEM, &publish_of(&draft), admin)
        .await
        .unwrap();
    let unpublish = revisions
        .schedule(
            "articles",
            ITEM,
            &at("change", Some(json!({"status": "archived"}))),
            admin,
        )
        .await
        .unwrap();
    assert_eq!(
        (publish.state.as_str(), unpublish.changes.clone()),
        ("pending", json!({"status": "archived"}))
    );
    assert_eq!(revisions.run_due().await.unwrap(), 0, "nothing is due yet");
    assert_eq!(
        revisions
            .schedules("articles", ITEM, admin)
            .await
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn a_scheduled_change_waits_for_its_time_runs_once_and_publishes_a_draft_or_sets_fields() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let revisions = &env.services.revisions;
        two_are_scheduled(&env, &admin).await;
        make_due(&env).await;
        assert_eq!(revisions.run_due().await.unwrap(), 2);
        assert_eq!(revisions.run_due().await.unwrap(), 0, "each runs once");
        let q = headla_core::Query {
            fields: vec!["title".into(), "status".into()],
            ..Default::default()
        };
        let item = env
            .services
            .items
            .get("articles", ITEM, &q, &admin)
            .await
            .unwrap();
        assert_eq!(
            (item["title"].clone(), item["status"].clone()),
            (json!("Goes live"), json!("archived"))
        );
        let states: Vec<String> = revisions
            .schedules("articles", ITEM, &admin)
            .await
            .unwrap()
            .into_iter()
            .map(|s| s.state)
            .collect();
        assert_eq!(states, ["done", "done"]);
    })
    .await;
}

/// Three schedules: a publish whose draft is thrown away, a change by the editor, and one that is cancelled. Returns their keys.
async fn failing_and_cancelled(env: &Env, admin: &Caller, editor: &Caller) -> (i64, i64, i64) {
    let revisions = &env.services.revisions;
    let draft = revisions
        .save_draft("articles", ITEM, &json!({"title": "Never"}), admin)
        .await
        .unwrap();
    let publish = revisions
        .schedule("articles", ITEM, &publish_of(&draft), admin)
        .await
        .unwrap();
    // The draft is thrown away before the time: nothing to publish.
    revisions
        .discard_draft("articles", ITEM, admin)
        .await
        .unwrap();
    // The editor schedules a change, then is not allowed to write any more: it fails and writes nothing.
    let own = revisions
        .schedule(
            "articles",
            ITEM,
            &at("change", Some(json!({"views": 4242}))),
            editor,
        )
        .await
        .unwrap();
    let cancelled = revisions
        .schedule(
            "articles",
            ITEM,
            &at("change", Some(json!({"views": 1}))),
            admin,
        )
        .await
        .unwrap();
    revisions
        .cancel_schedule("articles", ITEM, cancelled.id, admin)
        .await
        .unwrap();
    assert!(matches!(
        revisions
            .cancel_schedule("articles", ITEM, cancelled.id, admin)
            .await,
        Err(ApiError::NotFound(_))
    ));
    (publish.id, own.id, cancelled.id)
}

#[tokio::test]
async fn a_scheduled_change_that_cannot_run_ends_as_failed_with_the_reason_and_can_be_cancelled_before(
) {
    with_env(true, |env| async move {
        let (admin, editor) = admin_and_editor(&env).await;
        let revisions = &env.services.revisions;
        let (publish_id, own_id, cancelled_id) = failing_and_cancelled(&env, &admin, &editor).await;
        env.services
            .roles
            .set_grant("editor", "articles", "update", Some("deny"), None, &admin)
            .await
            .unwrap();
        make_due(&env).await;
        assert_eq!(revisions.run_due().await.unwrap(), 2);
        let all = revisions.schedules("articles", ITEM, &admin).await.unwrap();
        let of = |id: i64| all.iter().find(|s| s.id == id).unwrap();
        assert_eq!(of(publish_id).state, "failed");
        // A draft that is gone is a draft that was changed (issue #1853).
        assert_eq!(
            of(publish_id).error.as_deref(),
            Some("The draft was changed after this was scheduled.")
        );
        assert_eq!(
            of(own_id).state,
            "failed",
            "the editor could no longer write"
        );
        assert_eq!(of(cancelled_id).state, "cancelled");
        let q = headla_core::Query {
            fields: vec!["views".into()],
            ..Default::default()
        };
        let item = env
            .services
            .items
            .get("articles", ITEM, &q, &admin)
            .await
            .unwrap();
        assert_ne!(item["views"], json!(4242));
    })
    .await;
}

/// Let the author change every article, and refuse every change of the editor after which an article is no draft.
async fn drafts_only_for_the_editor(env: &Env, admin: &Caller) {
    let every = json!({"id": {"_gt": 0}});
    for policy in [
        json!({"role": "author", "collection": "articles", "privilege": "update", "name": "every article", "using": every}),
        json!({"role": "editor", "collection": "articles", "privilege": "update", "name": "drafts only", "using": every,
            "check": {"status": {"_eq": "draft"}}}),
    ] {
        let saved = env.services.roles.save_row_policy(None, &policy, admin);
        saved.await.unwrap();
    }
}

// Issue #1639. The closest test is `the_reason_of_a_failed_schedule_is_told_only_to_who_may_read_its_fields` in
// `links_the_caller_may_read.rs`. It cannot be extended: that file is at the size limit, and its reason speaks of a field, not of a policy.
#[tokio::test]
async fn the_name_of_a_row_policy_in_a_reason_is_told_only_to_who_set_the_change_or_reads_the_policies(
) {
    with_env(true, |env| async move {
        let (admin, editor) = admin_and_editor(&env).await;
        let author = env.caller("author@example.com", AUTHOR_PW).await.unwrap();
        let (revisions, roles) = (&env.services.revisions, &env.services.roles);
        drafts_only_for_the_editor(&env, &admin).await;
        // Article 2 is published.
        let change = at("change", Some(json!({"views": 4242})));
        let set = revisions.schedule("articles", ITEM, &change, &editor).await;
        set.unwrap();
        make_due(&env).await;
        assert_eq!(revisions.run_due().await, Ok(1));
        let told = async |who: &Caller| {
            let mut all = revisions.schedules("articles", ITEM, who).await.unwrap();
            all.remove(0).error.unwrap()
        };
        let full = "Not allowed by the row policies of your role: \"drafts only\".";
        let general = "This change could not be made, for a reason about a value that your role may not see. Ask an administrator.";
        assert_eq!(told(&editor).await, full, "who set the change");
        assert_eq!(told(&author).await, general, "somebody else");
        assert_eq!(told(&admin).await, full, "an administrator");
        let reads = roles.set_grant("author", "headla:roles", "select", Some("allow"), None, &admin);
        reads.await.unwrap();
        assert_eq!(told(&author).await, full, "who may read the policies");
    })
    .await;
}
