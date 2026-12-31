//! Tests of the plain parts of revisions, drafts and schedules: the comparison of two versions, what may be put back, and what a schedule has to say.

use super::*;
use serde_json::json;

const NOW: i64 = 1_800_000_000;

fn new(run_at: &str, action: &str, changes: Option<Value>) -> NewSchedule {
    NewSchedule {
        run_at: run_at.into(),
        action: action.into(),
        changes,
        draft_version: None,
    }
}

fn field_of(e: ApiError) -> String {
    e.field_errors()
        .first()
        .map(|f| f.field.clone())
        .unwrap_or_default()
}

#[test]
fn two_versions_are_compared_field_by_field_and_a_field_only_one_has_counts_as_changed() {
    let left = json!({"id": 1, "title": "Old", "views": 3});
    let right = json!({"id": 1, "title": "New", "views": 3, "slug": "new"});
    let diff = compare(&left, &right);
    let seen: Vec<(&str, bool)> = diff.iter().map(|d| (d.field.as_str(), d.changed)).collect();
    assert_eq!(
        seen,
        [
            ("id", false),
            ("title", true),
            ("views", false),
            ("slug", true)
        ]
    );
    assert_eq!(
        (&diff[1].left, &diff[1].right),
        (&json!("Old"), &json!("New"))
    );
    assert_eq!(diff[3].left, Value::Null);
    assert!(compare(&Value::Null, &Value::Null).is_empty());
}

#[test]
fn a_version_is_put_back_with_the_fields_a_person_fills_in_now_and_only_those_the_caller_may_write()
{
    let data = json!({"id": 1, "title": "Old", "views": 3, "date_updated": "x", "deleted": "y"});
    // `added` came after the version, which has no value for it.
    let own = ["title", "views", "added"].map(String::from);
    assert_eq!(
        restorable(&data, &own, None),
        json!({"title": "Old", "views": 3})
    );
    let writable = ["title", "deleted"].map(String::from);
    assert_eq!(
        restorable(&data, &own, Some(&writable)),
        json!({"title": "Old"})
    );
    assert_eq!(restorable(&Value::Null, &own, None), json!({}));
}

#[test]
fn a_schedule_has_a_time_in_the_future_and_not_too_far_ahead() {
    let ok = |at: &str| check_schedule(&new(at, "publish", None), NOW);
    let (secs, action, changes) = ok("2027-06-01T09:00:00Z").unwrap();
    assert_eq!(
        (secs > NOW, action, changes),
        (true, ScheduleAction::Publish, json!({}))
    );
    assert_eq!(field_of(ok("2001-01-01T00:00:00Z").unwrap_err()), "run_at");
    assert_eq!(field_of(ok("next tuesday").unwrap_err()), "run_at");
    // Issue #1357: UTC only, as the document says; an offset is refused with a message that says UTC.
    assert!(ok("2027-06-01T09:00:00+00:00").is_ok());
    assert_eq!(
        field_of(ok("2027-06-01T09:00:00+00").unwrap_err()),
        "run_at"
    );
    let offset = ok("2027-06-01T09:00:00+02:00").unwrap_err();
    assert!(format!("{offset:?}").contains("UTC"), "{offset:?}");
    assert_eq!(field_of(ok("2099-01-01T00:00:00Z").unwrap_err()), "run_at");
}

#[test]
fn a_change_names_fields_and_a_publish_names_none() {
    let at = "2027-06-01T09:00:00Z";
    let set = new(at, "change", Some(json!({"status": "archived"})));
    assert_eq!(
        check_schedule(&set, NOW).unwrap().2,
        json!({"status": "archived"})
    );
    for bad in [
        new(at, "change", None),
        new(at, "change", Some(json!({}))),
        new(at, "change", Some(json!({"id": 5}))),
        new(at, "change", Some(json!(["status"]))),
        new(at, "publish", Some(json!({"status": "x"}))),
    ] {
        assert_eq!(
            field_of(check_schedule(&bad, NOW).unwrap_err()),
            "changes",
            "{bad:?}"
        );
    }
    assert_eq!(
        field_of(check_schedule(&new(at, "explode", None), NOW).unwrap_err()),
        "action"
    );
    // Only a publish is for a version of the draft (issue #1853).
    let for_a_version = |schedule| NewSchedule {
        draft_version: Some(7),
        ..schedule
    };
    let refused = check_schedule(&for_a_version(set), NOW).unwrap_err();
    assert_eq!(field_of(refused), "draft_version");
    let publish = for_a_version(new(at, "publish", None));
    assert!(check_schedule(&publish, NOW).is_ok());
}

// Closest test: `a_change_names_fields_and_a_publish_names_none` above, about what a request says; this is about the draft it is for.
#[test]
fn a_draft_is_as_seen_only_in_the_version_that_was_looked_at() {
    let draft = Draft {
        collection: "articles".into(),
        item: Key::Number(1),
        version: 7,
        data: json!({"title": "secret"}),
        presets: vec![],
        user: None,
        updated_at: "2026-12-29T10:00:00Z".into(),
        hidden: false,
        previous_version: None,
    };
    assert_eq!(draft.is_as_seen(7), Ok(()));
    for other in [0, 6, 8] {
        let refused = draft.is_as_seen(other).unwrap_err();
        assert_eq!((refused.status(), refused.code()), (409, "STATE_CONFLICT"));
        let said = refused.public_message();
        assert!(
            !said.contains("title") && !said.contains("secret"),
            "{said}"
        );
    }
}

#[test]
fn the_actions_are_written_and_read_back() {
    for a in ScheduleAction::ALL {
        assert_eq!(ScheduleAction::parse(a.as_str()), Some(a));
    }
    assert_eq!(ScheduleAction::parse("Publish"), None);
}
