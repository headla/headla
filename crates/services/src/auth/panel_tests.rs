//! Who may have a browser session of the admin (issue #1119), with fake repositories: a refused person's session ends, an allowed
//! person's stays, and the log says who was refused.
//!
//! The closest tests are those of `security_tests.rs`, whose Ann they use; they end sessions by a change of the person, and that file is
//! about password and version changes, so the switch of a role has a file of its own.

use crate::auth::security_tests::{ann_in_two, caller, with_ann_in};
use crate::auth::AuthService;
use crate::testing::{logs, role, Fakes};
use crate::users::UserPatch;
use headla_core::*;
use std::sync::atomic::Ordering;

/// A project with the roles `shopper` (may not use the admin) and `editor`; the signed-in role has the switch `signed_in`.
fn project(signed_in: bool) -> Snapshot {
    let off = |id: &str| Role {
        admin_access: false,
        ..role(id, false)
    };
    let signed_in = Role {
        admin_access: signed_in,
        ..role(AUTHENTICATED_ROLE, false)
    };
    Snapshot {
        roles: vec![off("shopper"), role("editor", false), signed_in],
        ..Default::default()
    }
}

/// Ann holds `roles` in that project, in the snapshot too.
async fn ann_with(roles: &[&str], signed_in: bool) -> (crate::Services, Fakes) {
    let mut snap = project(signed_in);
    snap.user_roles = roles
        .iter()
        .map(|r| UserRole {
            user_id: "u1".into(),
            role_id: r.to_string(),
        })
        .collect();
    with_ann_in(snap, roles).await
}

#[tokio::test]
async fn a_person_who_may_not_use_the_admin_loses_the_session_and_only_that_one() {
    let (s, _f) = ann_with(&["shopper"], true).await;
    let (me, mine, other) = ann_in_two(&s).await;
    let (logged, _capture) = logs::capture_lines();
    let refused = s.auth.panel_allowed(&me).await;
    let Err(ApiError::ForbiddenBecause(why)) = refused else {
        panic!("not refused: {refused:?}")
    };
    assert_eq!(why, "This account may not use the admin.");
    assert!(AuthService::is_panel_refusal(&ApiError::ForbiddenBecause(
        why
    )));
    let elsewhere = ApiError::ForbiddenBecause("Not from here.".into());
    assert!(!AuthService::is_panel_refusal(&elsewhere));
    assert!(caller(&s, &mine.access_token).await.is_err(), "ended");
    assert!(s.auth.refresh(&mine.refresh_token).await.is_err());
    assert!(caller(&s, &other.access_token).await.is_ok(), "the other");
    let lines = logs::names(&logged).join("\n");
    assert!(
        lines.contains("panel_refused") && lines.contains("u1"),
        "{lines}"
    );
    assert!(!lines.contains(&mine.access_token), "{lines}");
}

#[tokio::test]
async fn a_person_who_may_use_the_admin_keeps_the_session() {
    for (roles, signed_in) in [(&["shopper", "editor"][..], false), (&[], true)] {
        let (s, _f) = ann_with(roles, signed_in).await;
        let (me, mine, _) = ann_in_two(&s).await;
        assert_eq!(s.auth.panel_allowed(&me).await, Ok(()), "{roles:?}");
        assert!(caller(&s, &mine.access_token).await.is_ok(), "{roles:?}");
    }
}

#[tokio::test]
async fn a_refusal_stays_a_refusal_when_the_session_cannot_be_removed() {
    let (s, f) = ann_with(&[], false).await;
    let (me, _, _) = ann_in_two(&s).await;
    let (logged, _capture) = logs::capture();
    f.sessions.fail_delete.store(true, Ordering::SeqCst);
    let refused = s.auth.panel_allowed(&me).await;
    assert!(matches!(refused, Err(ApiError::ForbiddenBecause(_))));
    let names = logs::names(&logged);
    assert!(
        names.contains(&"panel_session_not_ended".into()),
        "{names:?}"
    );
    // A caller who is no person (an API token) has no browser session at all.
    let nobody = s.auth.panel_allowed(&Caller::anon()).await;
    assert!(matches!(nobody, Err(ApiError::Forbidden)));
}

/// The closest test is the one above. It cannot be extended: there the caller of the session is known and the refusal is the answer, and
/// here only the refresh token is, with no answer but the log.
#[tokio::test]
async fn a_sign_in_nobody_gets_is_ended_and_a_fault_of_that_is_logged() {
    let (s, f) = ann_with(&["editor"], true).await;
    let (_, mine, other) = ann_in_two(&s).await;
    let (logged, _capture) = logs::capture_lines();
    let named = |event: &str| logs::names(&logged).iter().any(|line| line.contains(event));
    f.sessions.fail_delete.store(true, Ordering::SeqCst);
    s.auth.end_unanswered_sign_in(&mine.refresh_token).await;
    assert!(named("sign_in_not_ended"), "{:?}", logs::names(&logged));
    let lines = logs::names(&logged).join("\n");
    assert!(!lines.contains(&mine.refresh_token), "{lines}");
    assert!(caller(&s, &mine.access_token).await.is_ok(), "still there");
    f.sessions.fail_delete.store(false, Ordering::SeqCst);
    if let Ok(mut lines) = logged.lock() {
        lines.clear();
    }
    // The second time the session is gone already, as after a refusal: that is no fault.
    for _ in 0..2 {
        s.auth.end_unanswered_sign_in(&mine.refresh_token).await;
        assert!(caller(&s, &mine.access_token).await.is_err(), "ended");
    }
    assert!(!named("sign_in_not_ended"), "{:?}", logs::names(&logged));
    assert!(caller(&s, &other.access_token).await.is_ok(), "the other");
}

#[tokio::test]
async fn the_signed_in_person_is_told_whether_they_may_use_the_admin() {
    for (roles, told) in [(&["shopper"][..], false), (&["editor"], true)] {
        let (s, _f) = ann_with(roles, true).await;
        let (me, _, _) = ann_in_two(&s).await;
        let shown = s.users.me(&me).await.map(|m| m.admin_access);
        assert_eq!(shown, Ok(told), "{roles:?}");
        // The switch is no grant: the person changes their own name either way.
        let name = UserPatch {
            first_name: Some("Anna".into()),
            ..Default::default()
        };
        assert!(s.users.update("u1", &name, &me).await.is_ok(), "{roles:?}");
    }
}
