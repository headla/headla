//! ActivityService with a fake repository: who may read the log, and which
//! changed values each caller sees.

use super::*;
use crate::testing::{grant, role, services};
use serde_json::{json, Value};

fn articles() -> Collection {
    Collection {
        collection: "articles".into(),
        fields: ["id", "title", "secret"]
            .iter()
            .map(|n| Field::new(n, FieldType::String))
            .collect(),
        ..Default::default()
    }
}

fn entry() -> Activity {
    Activity {
        id: 1,
        action: "update".into(),
        user: Some("u1".into()),
        timestamp: "2026-11-25T08:00:00.000Z".into(),
        collection: "articles".into(),
        item: "7".into(),
        ip_address: None,
        user_agent: None,
        request_id: Some("req-1".into()),
        before: Some(json!({"title": "Old", "secret": "a"})),
        after: Some(json!({"title": "New", "secret": "b"})),
    }
}

fn editor() -> Caller {
    Caller {
        user: Some("e".into()),
        roles: vec!["editor".into()],
        ..Caller::anon()
    }
}

fn snapshot(columns: Option<Vec<String>>, policy: bool) -> Snapshot {
    let mut read = grant("editor", "articles", "select", "allow");
    read.columns = columns;
    Snapshot {
        roles: vec![role("editor", false)],
        user_roles: vec![UserRole {
            user_id: "e".into(),
            role_id: "editor".into(),
        }],
        collections: vec![articles()],
        grants: vec![grant("editor", "headla:activity", "select", "allow"), read],
        row_policies: if policy {
            vec![RowPolicy {
                id: 1,
                role_id: "editor".into(),
                collection: "articles".into(),
                privilege: "select".into(),
                name: "mine".into(),
                using_expr: None,
                check_expr: None,
            }]
        } else {
            vec![]
        },
        ..Default::default()
    }
}

/// The one entry `who` gets back (or why not).
async fn seen(snap: Snapshot, who: &Caller) -> Result<Activity, String> {
    let (s, f) = services(snap);
    if let Ok(mut e) = f.activity.entries.lock() {
        e.push(entry());
    }
    let q = ActivityQuery {
        limit: 10,
        ..Default::default()
    };
    let list = s.activity.list(&q, who).await.map_err(|e| e.to_string())?;
    list.into_iter()
        .next()
        .ok_or_else(|| "no entry".to_string())
}

fn values(e: Result<Activity, String>) -> Result<(Option<Value>, Option<Value>), String> {
    e.map(|e| (e.before, e.after))
}

#[tokio::test]
async fn readers_of_the_collection_see_the_changed_values() {
    let e = seen(snapshot(None, false), &editor()).await;
    assert_eq!(values(e.clone()), Ok((entry().before, entry().after)));
    assert_eq!(e.map(|e| e.request_id), Ok(Some("req-1".to_string())));
}

#[tokio::test]
async fn column_grants_cut_the_values() {
    let e = seen(snapshot(Some(vec!["title".into()]), false), &editor()).await;
    assert_eq!(
        values(e),
        Ok((Some(json!({"title": "Old"})), Some(json!({"title": "New"}))))
    );
}

#[tokio::test]
async fn row_policies_and_missing_grants_hide_the_values() {
    let limited = seen(snapshot(None, true), &editor()).await;
    assert_eq!(values(limited), Ok((None, None)));
    let mut no_read = snapshot(None, false);
    no_read.grants.retain(|g| g.collection != "articles");
    let e = seen(no_read, &editor()).await;
    assert_eq!(values(e.clone()), Ok((None, None)));
    assert_eq!(
        e.map(|e| e.item),
        Ok("7".to_string()),
        "the entry itself is still listed"
    );
    // Issue #576: the public read grant, limited by a row policy, reaches the person too, and so does its limit; it does not
    // hide what the editor's own grant, which no row policy limits, lets them read.
    let mut public = snapshot(None, false);
    let mut row_limit = snapshot(None, true).row_policies;
    row_limit[0].role_id = ANON_ROLE.into();
    public.row_policies = row_limit;
    public
        .grants
        .push(grant(ANON_ROLE, "articles", "select", "allow"));
    assert_eq!(
        values(seen(public.clone(), &editor()).await),
        Ok((entry().before, entry().after))
    );
    public
        .grants
        .retain(|g| !(g.collection == "articles" && g.role_id == "editor"));
    assert_eq!(values(seen(public, &editor()).await), Ok((None, None)));
}

// Closest test: `readers_of_the_collection_see_the_changed_values` above, whose entry is about an item of the project.
#[tokio::test]
async fn an_entry_about_a_grant_or_a_row_policy_is_not_one_of_a_collection_with_that_name() {
    // Such a collection can't be made since issue #1315; a project may still have one from before.
    for name in ["grants", "row_policies"] {
        let mut snap = snapshot(None, false);
        snap.collections[0].collection = name.into();
        snap.grants[1].collection = name.into();
        let a = Access::build(snap).await.unwrap();
        let about = Activity {
            collection: name.into(),
            ..entry()
        };
        let shown = redact(about.clone(), &a, &editor());
        assert_eq!((shown.before, shown.after), (None, None), "{name}");
        let all = redact(about.clone(), &a, &Caller::system(None));
        assert_eq!((all.before, all.after), (about.before, about.after));
    }
}

// Closest test: the one above. `files` is a system collection too, but its items have grants, and an entry is about one of them.
#[tokio::test]
async fn an_entry_about_a_file_shows_its_values_to_a_reader_of_files() {
    let mut snap = snapshot(None, false);
    snap.collections[0].collection = "files".into();
    snap.grants[1].collection = "files".into();
    let a = Access::build(snap).await.unwrap();
    let about = Activity {
        collection: "files".into(),
        ..entry()
    };
    let shown = redact(about.clone(), &a, &editor());
    assert_eq!((shown.before, shown.after), (about.before, about.after));
}

#[tokio::test]
async fn superusers_see_everything_and_others_need_the_log_grant() {
    let sys = Caller::system(None);
    let e = seen(snapshot(Some(vec![]), true), &sys).await;
    assert_eq!(values(e), Ok((entry().before, entry().after)));
    let (s, _) = services(Snapshot::default());
    let q = ActivityQuery::default();
    assert!(s.activity.list(&q, &editor()).await.is_err());
}

#[tokio::test]
async fn bad_days_are_refused() {
    let (s, _) = services(snapshot(None, false));
    for (from, to) in [
        ("2026-13-01", "2026-12-01"),
        ("2026-02-30", "2026-03-01"),
        ("yesterday", "2026-12-01"),
    ] {
        let q = ActivityQuery {
            from: Some(from.into()),
            to: Some(to.into()),
            ..Default::default()
        };
        assert!(s.activity.list(&q, &editor()).await.is_err(), "{from}");
    }
    let ok = ActivityQuery {
        from: Some("2024-02-29".into()),
        ..Default::default()
    };
    assert!(s.activity.list(&ok, &editor()).await.is_ok());
}
