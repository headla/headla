//! JobService with fake repositories: who may look and act, and what the two
//! actions refuse.

use crate::testing::{actions, grant, role, services, watcher};
use headla_core::*;

fn snap() -> Snapshot {
    Snapshot {
        roles: vec![role("admin", true), role("watcher", false)],
        grants: vec![grant("watcher", "headla:jobs", "select", "allow")],
        user_roles: vec![UserRole {
            user_id: "w".into(),
            role_id: "watcher".into(),
        }],
        ..Default::default()
    }
}

fn page() -> JobFilter {
    JobFilter {
        limit: 25,
        ..Default::default()
    }
}

#[tokio::test]
async fn nobody_sees_jobs_without_a_grant_and_a_watcher_cannot_act() {
    let (s, f) = services(snap());
    f.jobs.add("j1", "webhook.send", "failed");
    let anon = Caller::anon();
    assert!(matches!(
        s.jobs.list(page(), &anon).await,
        Err(ApiError::Forbidden)
    ));
    assert!(matches!(
        s.jobs.stats(&anon).await,
        Err(ApiError::Forbidden)
    ));
    let w = watcher();
    assert_eq!(s.jobs.list(page(), &w).await.map(|l| l.1), Ok(1));
    assert!(s.jobs.get("j1", &w).await.is_ok());
    assert!(matches!(
        s.jobs.retry("j1", &w).await,
        Err(ApiError::Forbidden)
    ));
    assert!(matches!(
        s.jobs.cancel("j1", &w).await,
        Err(ApiError::Forbidden)
    ));
    assert!(actions(&f.log).is_empty(), "nothing was changed");
    let root = Caller::system(None);
    assert!(s.jobs.retry("j1", &root).await.is_ok());
}

#[tokio::test]
async fn the_list_filters_by_state_and_name_and_refuses_an_unknown_state() {
    let (s, f) = services(snap());
    f.jobs.add("a", "webhook.send", "failed");
    f.jobs.add("b", "webhook.send", "done");
    f.jobs.add("c", "email.send", "failed");
    let root = Caller::system(None);
    let by = |state: Option<&str>, name: Option<&str>| JobFilter {
        state: state.map(String::from),
        name: name.map(String::from),
        limit: 25,
        offset: 0,
    };
    let failed = s
        .jobs
        .list(by(Some("failed"), None), &root)
        .await
        .map(|l| l.1);
    assert_eq!(failed, Ok(2));
    let mixed = s
        .jobs
        .list(by(Some("failed"), Some("email.send")), &root)
        .await;
    assert_eq!(mixed.map(|l| l.0[0].id.clone()), Ok("c".to_string()));
    let bad = s.jobs.list(by(Some("sleeping"), None), &root).await;
    assert!(matches!(bad, Err(ApiError::InvalidQuery(_))));
    let stats = s.jobs.stats(&root).await.unwrap_or_default();
    assert_eq!((stats.failed, stats.done_24h), (2, 1));
}

#[tokio::test]
async fn retry_and_cancel_check_the_state_and_are_logged() {
    let (s, f) = services(snap());
    for (id, state) in [("f", "failed"), ("q", "queued")] {
        f.jobs.add(id, "x.y", state);
    }
    let root = Caller::system(None);
    let retried = s.jobs.retry("f", &root).await.map(|j| j.state);
    assert_eq!(retried, Ok("queued".to_string()));
    let cancelled = s.jobs.cancel("q", &root).await.map(|j| j.state);
    assert_eq!(cancelled, Ok("cancelled".to_string()));
    assert!(
        s.jobs.retry("q", &root).await.is_ok(),
        "a cancelled job can be retried"
    );
    assert_eq!(
        actions(&f.log),
        vec!["retry jobs f", "cancel jobs q", "retry jobs q"]
    );
}

#[tokio::test]
async fn a_running_or_finished_job_is_not_touched_and_a_missing_one_is_not_found() {
    let (s, f) = services(snap());
    for (id, state) in [("r", "running"), ("d", "done")] {
        f.jobs.add(id, "x.y", state);
    }
    let root = Caller::system(None);
    for (id, state) in [("r", "running"), ("d", "done")] {
        let retry = s.jobs.retry(id, &root).await.err();
        let e = retry.unwrap_or(ApiError::forbidden());
        assert_eq!(
            (e.status(), e.code()),
            (409, "STATE_CONFLICT"),
            "retry {id}"
        );
        assert!(e.public_message().contains(state));
        let cancel = s.jobs.cancel(id, &root).await.err();
        assert_eq!(cancel.map(|e| e.status()), Some(409), "cancel {id}");
    }
    for missing in [
        s.jobs.retry("nope", &root).await,
        s.jobs.cancel("nope", &root).await,
        s.jobs.get("nope", &root).await,
    ] {
        assert!(matches!(missing, Err(ApiError::NotFound(_))));
    }
    assert!(actions(&f.log).is_empty(), "nothing was changed");
}
