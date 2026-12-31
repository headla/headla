//! Tokens and sessions with fake repositories, continued (OWASP ASVS V7, V9): the access token
//! key and audience, a deleted person, the profile patch, a renewed session and a change of roles (#574).

use super::security_tests::{caller, ended, two_sessions, with_ann, with_ann_in, NEW_PASSWORD};
use crate::users::{OwnSession, UserPatch};
use headla_core::*;

#[tokio::test]
async fn access_tokens_use_a_derived_key_and_this_projects_audience() {
    // RFC 8725 section 3.5 and OWASP JWT Cheat Sheet ("Do not reuse the same secret for another
    // purpose"): the key is derived from the server secret; section 3.9: the audience is checked.
    use super::tokens::{sign, Subject};
    let (s, _f) = with_ann().await;
    let (mine, _) = two_sessions(&s).await;
    assert!(caller(&s, &mine.access_token).await.is_ok());
    let secret = b"0123456789abcdef0123456789abcdef";
    let made = |key: &[u8], aud: &str| {
        let who = Subject {
            user: "u1",
            roles: vec![],
            session: "s1",
            version: 0,
            audience: aud,
        };
        sign(key, who, super::tokens::now()).unwrap_or_default()
    };
    let derived = headla_secrets::derive_key(secret, "access-token");
    let url = "http://127.0.0.1:8800";
    // A real sign-in works (above); the same token made with another audience, with the raw
    // secret or with the key of another purpose does not.
    let wrong_audience = made(&derived, "https://another.example.com");
    assert!(matches!(
        caller(&s, &wrong_audience).await,
        Err(ApiError::InvalidToken)
    ));
    let raw_secret = made(secret, url);
    assert!(
        matches!(caller(&s, &raw_secret).await, Err(ApiError::InvalidToken)),
        "a token signed with the secret itself is not accepted"
    );
    assert_ne!(derived.as_slice(), secret.as_slice());
    let other_purpose = made(&headla_secrets::derive_key(secret, "smtp-password"), url);
    assert!(matches!(
        caller(&s, &other_purpose).await,
        Err(ApiError::InvalidToken)
    ));
}

#[tokio::test]
async fn a_deleted_person_is_signed_out_at_once() {
    // ASVS V7.4.2: all sessions end when an account is disabled or deleted.
    let (s, _f) = with_ann().await;
    let (a, b) = two_sessions(&s).await;
    assert!(caller(&s, &a.access_token).await.is_ok());
    assert!(s.users.delete("u1", &Caller::system(None)).await.is_ok());
    for t in [&a, &b] {
        assert!(matches!(
            caller(&s, &t.access_token).await,
            Err(ApiError::InvalidToken)
        ));
        assert!(s.auth.refresh(&t.refresh_token).await.is_err());
    }
}

#[tokio::test]
async fn your_own_password_cannot_be_set_through_the_profile_patch() {
    let (s, _, me, mine) = super::security_tests::ann_signed_in().await;
    let patch = UserPatch {
        password: Some(NEW_PASSWORD.into()),
        ..Default::default()
    };
    let r = s.users.update("u1", &patch, &me).await;
    assert_eq!(
        r.err()
            .map(|e| e.field_errors()[0].field.clone())
            .as_deref(),
        Some("password")
    );
    assert!(caller(&s, &mine.access_token).await.is_ok());
}

#[tokio::test]
async fn a_renewed_session_keeps_its_identity_device_and_start() {
    let (s, _f) = with_ann().await;
    let (mine, _) = two_sessions(&s).await;
    let before = caller(&s, &mine.access_token)
        .await
        .ok()
        .and_then(|c| c.session);
    let Ok(renewed) = s.auth.refresh(&mine.refresh_token).await else {
        panic!("refresh failed")
    };
    let after = caller(&s, &renewed.access_token)
        .await
        .ok()
        .and_then(|c| c.session);
    assert!(before.is_some() && before == after);
    let me = caller(&s, &renewed.access_token)
        .await
        .unwrap_or_else(|_| Caller::anon());
    let list = s.sessions.list_own(&me).await.unwrap_or_default();
    assert_eq!(list.len(), 2, "renewing does not add a session");
    assert!(
        list.iter()
            .any(|i| i.current && i.device == "Firefox on Linux"),
        "{list:?}"
    );
}

#[tokio::test]
async fn the_rate_limit_counts_a_person_by_a_valid_token_and_everything_else_by_address() {
    let (s, _f) = with_ann().await;
    let (mine, _) = two_sessions(&s).await;
    let ip = Some("203.0.113.9");
    // A valid access token counts for the person, whatever the address.
    assert_eq!(
        s.auth.rate_keys(Some(&mine.access_token), ip),
        vec!["user:u1"]
    );
    // No token, or one that is not valid, counts for the address (a forged one cannot make
    // up a new person to count for).
    assert_eq!(s.auth.rate_keys(None, ip), vec!["ip:203.0.113.9"]);
    assert_eq!(
        s.auth.rate_keys(Some("garbage"), ip),
        vec!["ip:203.0.113.9"]
    );
    assert_eq!(s.auth.rate_keys(None, None), vec!["ip:unknown"]);
    // An API token counts for the address and then for its digest, and the secret is never in a key. The address comes first,
    // so one over its limit cannot fill the counters with made-up tokens (issue #1864).
    let secret = "hla_0123456789abcdef";
    let keys = s.auth.rate_keys(Some(secret), ip);
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0], "ip:203.0.113.9");
    assert!(keys[1].starts_with("token:") && !keys[1].contains("0123456789abcdef"));
}

// Issue #574: a change of a person's roles ends their sessions. The closest test is
// `an_administrator_setting_a_password_ends_every_session` in security_tests.rs (the same two sessions and a change by an
// administrator); that file is near the 300-line limit, so the role changes live here.

/// A project with an Administrator role and an editor role; Ann holds `held` there.
fn staff(held: &[&str]) -> Snapshot {
    use crate::testing::role;
    Snapshot {
        roles: vec![
            role(ANON_ROLE, false),
            role("admin", true),
            role("editor", false),
        ],
        user_roles: held
            .iter()
            .map(|r| UserRole {
                user_id: "u1".into(),
                role_id: r.to_string(),
            })
            .collect(),
        ..Default::default()
    }
}

fn roles(list: &[&str]) -> UserPatch {
    UserPatch {
        roles: Some(list.iter().map(|r| r.to_string()).collect()),
        ..Default::default()
    }
}

fn version(f: &crate::testing::Fakes) -> i64 {
    f.users
        .users
        .lock()
        .map(|u| u[0].token_version)
        .unwrap_or(-1)
}

/// The ids of the session rows still stored, sorted.
fn rows(f: &crate::testing::Fakes) -> Vec<String> {
    let mut ids: Vec<String> = f
        .sessions
        .sessions
        .lock()
        .map(|m| m.values().map(|s| s.id.clone()).collect())
        .unwrap_or_default();
    ids.sort();
    ids
}

#[tokio::test]
async fn a_change_of_roles_ends_every_session_and_a_change_of_name_or_the_same_roles_does_not() {
    let (s, f) = with_ann_in(staff(&[]), &[]).await;
    let (a, b) = two_sessions(&s).await;
    let sys = Caller::system(None);
    let renamed = UserPatch {
        first_name: Some("Annie".into()),
        ..Default::default()
    };
    assert_eq!(
        s.users.update("u1", &renamed, &sys).await.ok(),
        Some(OwnSession::Kept)
    );
    let Ok(a) = s.auth.refresh(&a.refresh_token).await else {
        panic!("a change of name ended the session")
    };
    assert_eq!(version(&f), 0);
    let promoted = s.users.update("u1", &roles(&["editor"]), &sys).await;
    assert_eq!(
        promoted.ok(),
        Some(OwnSession::Kept),
        "the system has no session of Ann's"
    );
    assert_eq!(version(&f), 1, "the role change raised the version");
    assert!(rows(&f).is_empty(), "the ended sessions' rows are removed");
    for t in [&a, &b] {
        ended(&s, t).await;
    }
    // The same role set again (here in a request that also renames) leaves the version as it is.
    let (fresh, _) = two_sessions(&s).await;
    let same = UserPatch {
        first_name: Some("Ann".into()),
        ..roles(&["editor"])
    };
    assert!(s.users.update("u1", &same, &sys).await.is_ok());
    assert_eq!(version(&f), 1);
    assert!(s.auth.refresh(&fresh.refresh_token).await.is_ok());
}

#[tokio::test]
async fn a_person_who_changes_their_own_roles_gets_new_tokens_and_the_old_ones_end() {
    let (s, f) = with_ann_in(staff(&["admin"]), &["admin"]).await;
    let (mine, other) = two_sessions(&s).await;
    let me = caller(&s, &mine.access_token)
        .await
        .unwrap_or_else(|_| Caller::anon());
    let own = s
        .users
        .update("u1", &roles(&["admin", "editor"]), &me)
        .await;
    let Ok(own) = own else {
        panic!("own role change refused: {:?}", own.err())
    };
    assert_eq!(own, OwnSession::Renew(1), "renewed at the raised version");
    // The ended rows are removed at once: only the row of the session the change came from stays.
    assert_eq!(rows(&f), vec![me.session.clone().unwrap_or_default()]);
    let Ok(Some(renewed)) = s.auth.renew_own(&me, own).await else {
        panic!("no new tokens for the own session")
    };
    assert!(caller(&s, &renewed.access_token).await.is_ok());
    assert_ne!(renewed.refresh.refresh_token, mine.refresh_token);
    assert!(s.auth.refresh(&renewed.refresh.refresh_token).await.is_ok());
    for t in [&mine, &other] {
        ended(&s, t).await;
    }
    // A change that renews nothing gives no tokens.
    assert!(matches!(
        s.auth.renew_own(&me, OwnSession::Kept).await,
        Ok(None)
    ));
}

#[tokio::test]
async fn a_role_save_that_fails_leaves_the_version_and_the_sessions_as_they_were() {
    let (s, f) = with_ann_in(staff(&[]), &[]).await;
    let (a, b) = two_sessions(&s).await;
    f.users
        .fail_update
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let r = s
        .users
        .update("u1", &roles(&["editor"]), &Caller::system(None))
        .await;
    assert!(r.is_err(), "the test double refuses the save");
    assert_eq!(version(&f), 0, "the version is raised only with the roles");
    for t in [&a, &b] {
        assert!(caller(&s, &t.access_token).await.is_ok());
        assert!(s.auth.refresh(&t.refresh_token).await.is_ok());
    }
}
