//! Which fields of a version a restore writes (issue #1539), and how a planned change ends when the rights cannot be read (issue #1641).
//!
//! The closest test of the first is `a_version_with_a_field_that_was_deleted_since_is_put_back_without_it` in
//! `tests/revision_model_changes.rs`, which puts a version back. It cannot be extended: the write leaves out what Headla
//! fills in by itself, so the item is the same whatever the restore hands to it.

use crate::testing::logs::capture_lines;
use crate::testing::{collection, grant, services, Fakes};
use headla_core::items::revisions::{Kept, Revision, Schedule, UNTOLD_REASON};
use headla_core::model::relations;
use headla_core::*;
use serde_json::json;

/// A project with the collection `notes`, whose fields are `fields`; a signed-in person may read and change it.
fn notes(fields: Vec<Field>) -> Snapshot {
    let may = |privilege| grant(AUTHENTICATED_ROLE, "notes", privilege, "allow");
    Snapshot {
        collections: vec![collection("notes", fields)],
        grants: vec![may("select"), may("update")],
        ..Default::default()
    }
}

#[tokio::test]
async fn a_restore_hands_on_only_the_fields_of_the_collection_that_a_person_fills_in() {
    let mut changed = Field::new("changed", FieldType::DateTime);
    changed.kind = Some("date-updated".into());
    let mut replies = relations::kind("o2m").unwrap().define("replies", "notes");
    replies.related_field = Some("parent".into());
    let parent = relations::kind("m2o").unwrap().define("parent", "notes");
    let title = Field::new("title", FieldType::String);
    let (s, f) = services(notes(vec![title, changed, replies, parent]));
    let system = Caller::system(None);
    let now = json!({"title": "Now"});
    let item = s.items.create("notes", &now, &system).await.unwrap();
    let version = Revision {
        id: 1,
        collection: "notes".into(),
        item,
        version: 1,
        action: "create".into(),
        user: None,
        created_at: "2026-11-29T10:00:00Z".into(),
        request_id: None,
        data: json!({
            "id": 1, "title": "Then", "changed": "2026-11-29T10:00:00Z", "replies": [2], "parent": null, "deleted": "x"
        }),
        before: json!({}),
        after: json!({}),
    };
    f.revisions.revisions.lock().unwrap().push(version);
    let written = s.revisions.to_restore("notes", item, 1, &system).await;
    let fields = written.map(|(_, fields)| fields);
    assert_eq!(fields, Ok(json!({"title": "Then", "parent": null})));
}

/// Issue #1641. The closest test is `a_scheduled_change_that_cannot_run_ends_as_failed_with_the_reason_and_can_be_cancelled_before` in
/// `tests/revision_schedules.rs`. It cannot be extended: it runs against PostgreSQL, where the reads of the rights cannot fail and work again
/// in the middle of a run.
#[tokio::test]
async fn a_change_whose_rights_cannot_be_read_ends_as_failed_and_the_next_ones_still_run() {
    let title = Field::new("title", FieldType::String);
    let (s, f) = services(notes(vec![title]));
    let system = Caller::system(None);
    let now = json!({"title": "Now"});
    let item = s.items.create("notes", &now, &system).await.unwrap();
    let kept = Kept {
        fields: json!({"title": "Then"}),
        presets: vec![],
    };
    // The rights of the first two are away; the second was set with a token, which is refused before the run looks at any right. The test below
    // has them away when a refusal is kept.
    for who in ["ada", "token:1", "ada"] {
        let set = (4_000_000_000, "change", &kept, None);
        let repo = &s.revisions.repo;
        let made = repo.add_schedule("notes", item, set, Some(who)).await;
        made.unwrap();
    }
    *f.snap.failing.lock().unwrap() = (0, 2);
    let (logged, guard) = capture_lines();
    assert_eq!(s.revisions.run_due().await, Ok(3));
    drop(guard);
    let ended = f.revisions.schedules.lock().unwrap().clone();
    let ended = ended
        .into_iter()
        .map(|s| (s.state, s.error, s.error_fields));
    let failed = || ("failed".into(), Some(UNTOLD_REASON.into()), vec![]);
    let done = ("done".to_string(), None, vec![]);
    assert_eq!(ended.collect::<Vec<_>>(), [failed(), failed(), done]);
    let logged = logged.lock().unwrap().join("\n");
    for reason in ["the data model cannot be read", "STATE_CONFLICT"] {
        assert!(logged.contains(reason), "{reason}: {logged}");
    }
}

/// A note, and a change that links it to a note that is not there.
async fn a_lost_link() -> (crate::Services, Fakes, Key, Kept) {
    let parent = relations::kind("m2o").unwrap().define("parent", "notes");
    let (s, f) = services(notes(vec![parent]));
    let system = Caller::system(None);
    let item = s.items.create("notes", &json!({}), &system).await.unwrap();
    let kept = Kept {
        fields: json!({"parent": 987_654}),
        presets: vec![],
    };
    (s, f, item, kept)
}

/// The closest test is the one above. It cannot be extended: its changes are refused before a value is looked at, and here the rights are away at
/// each read of the run in turn, the one after the refusal of the link among them.
#[tokio::test]
async fn the_key_of_a_refused_link_is_not_in_the_log_when_the_rights_cannot_be_read() {
    let (s, f, item, kept) = a_lost_link().await;
    let (logged, guard) = capture_lines();
    for working in 0..12 {
        let set = (4_000_000_000, "change", &kept, None);
        let made = s
            .revisions
            .repo
            .add_schedule("notes", item, set, Some("ada"));
        made.await.unwrap();
        *f.snap.failing.lock().unwrap() = (working, 1);
        assert_eq!(s.revisions.run_due().await, Ok(1));
    }
    drop(guard);
    let logged = logged.lock().unwrap().join("\n");
    let told = "UNKNOWN_REFERENCE in \"parent\"";
    assert!(logged.contains(told), "{logged}");
    assert!(!logged.contains("987654"), "{logged}");
}

/// The closest test is the one above. It cannot be extended: there the error of the read stays, so the change ends, and here it passes by itself, so
/// nobody knows yet whether the data model of now refuses the change (issue #1931).
#[tokio::test]
async fn a_change_waits_when_the_database_is_away_for_a_moment_at_any_read_of_the_data_model() {
    let (s, f, item, kept) = a_lost_link().await;
    *f.snap.fails_with.lock().unwrap() = ApiError::Unavailable("away".into());
    let repo = &s.revisions.repo;
    let set = repo.add_schedule("notes", item, (0, "change", &kept, None), Some("ada"));
    set.await.unwrap();
    let mut waited = 0;
    loop {
        *f.snap.failing.lock().unwrap() = (waited, 1);
        let ran = s.revisions.run_due().await;
        if f.snap.failing.lock().unwrap().1 == 1 {
            assert_eq!(ran, Ok(1), "every read answered");
            break;
        }
        assert_eq!(ran, Ok(0), "read {waited}");
        waited += 1;
        // The tries are not what this test is about.
        f.revisions.schedules.lock().unwrap()[0].tries = 0;
        assert!(waited < 20, "the run reads the data model without an end");
    }
    // One read before the change, which all of it is checked with, and one after its refusal.
    assert_eq!(waited, 2);
}

/// The closest test is the second above: there the rights are away at each read of the run in turn, here the field gets another name after each.
/// A change that was refused by the data model from before the new name waits (issue #1931). One that ends was refused by the data model of now, and
/// its reason never has a name of the field that is not kept beside it: that name would be shown to
/// everybody who lists the schedules.
#[tokio::test]
async fn a_reason_with_the_name_of_a_field_that_was_renamed_meanwhile_keeps_that_name_beside_it() {
    let project = |name: &str| {
        let text = |name: &str| Field::new(name, FieldType::String);
        let mut snap = notes(vec![text(name), text("body")]);
        snap.grants[1].columns = Some(vec!["body".into()]);
        snap
    };
    let (s, f) = services(project("title"));
    let system = Caller::system(None);
    let item = s.items.create("notes", &json!({}), &system).await.unwrap();
    let kept = Kept {
        fields: json!({"title": "Then"}),
        presets: vec![],
    };
    let (mut after_the_refusal, mut waited) = (0, 0);
    for reads in 0..12 {
        let repo = &s.revisions.repo;
        let set = repo.add_schedule("notes", item, (0, "change", &kept, None), Some("ada"));
        set.await.unwrap();
        *f.snap.snap.lock().unwrap() = project("title");
        *f.snap.later.lock().unwrap() = Some(project("headline"));
        *f.snap.reads_before_later.lock().unwrap() = reads;
        let ran = s.revisions.run_due().await;
        let renamed = f.snap.later.lock().unwrap().is_none();
        let ended = {
            let mut all = f.revisions.schedules.lock().unwrap();
            let last = all.last_mut().unwrap();
            // One that waits is taken away, so the next round has only its own.
            let over = Schedule {
                state: "cancelled".into(),
                ..last.clone()
            };
            std::mem::replace(last, over)
        };
        if ended.state == "pending" {
            assert_eq!((ran, renamed, ended.error), (Ok(0), true, None), "{reads}");
            waited += 1;
            continue;
        }
        assert_eq!((ran, ended.state.as_str()), (Ok(1), "failed"), "{reads}");
        let (reason, fields) = (ended.error.unwrap_or_default(), ended.error_fields);
        let says = reason.contains("\"title\"");
        assert_eq!(says, fields.contains(&"title".into()), "{reads}: {reason}");
        after_the_refusal += usize::from(says && renamed);
    }
    assert!(
        after_the_refusal > 0,
        "the name never changed after a refusal"
    );
    assert!(waited > 0, "the name never changed before a refusal");
}

/// The closest test is the one above. It cannot be extended: there the new name comes and stays, so the first read of a run is never newer than the
/// others, and here one read of the run in turn answers the data model from before a name that the field already has (issue #2014).
#[tokio::test]
async fn a_change_refused_by_an_old_data_model_that_only_one_read_of_the_run_answers_waits() {
    let project = |name: &str| notes(vec![Field::new(name, FieldType::String)]);
    let (s, f) = services(project("headline"));
    let system = Caller::system(None);
    let item = s.items.create("notes", &json!({}), &system).await.unwrap();
    let kept = Kept {
        fields: json!({"headline": "Then"}),
        presets: vec![],
    };
    let mut waited = 0;
    for others in 0..12 {
        let repo = &s.revisions.repo;
        let set = repo.add_schedule("notes", item, (0, "change", &kept, None), Some("ada"));
        set.await.unwrap();
        *f.snap.stale.lock().unwrap() = Some((others, project("title")));
        let ran = s.revisions.run_due().await;
        let last = f.revisions.schedules.lock().unwrap().pop().unwrap();
        let refused = (last.state.as_str(), last.error);
        if ran == Ok(0) {
            assert_eq!(refused, ("pending", None), "{others}");
            waited += 1;
        } else {
            assert_eq!((ran, refused), (Ok(1), ("done", None)), "{others}");
        }
    }
    assert_eq!(waited, 1, "a run checks a change with one data model");
}
