//! Sessions and tokens with fake repositories (OWASP ASVS V3): a password change ends the
//! other sessions (refresh AND access tokens) and keeps this one, an administrator's
//! password reset or suspension ends them all, and a raised token version ends every session
//! of the person: the old access token is refused and the refresh token no longer renews (#573).

use super::Origin;
use crate::testing::{services, user, Fakes};
use crate::users::UserPatch;
use crate::Services;
use headla_core::*;

pub(super) const PASSWORD: &str = "open sesame please";
pub(super) const NEW_PASSWORD: &str = "a different one 42";

pub(super) fn from(agent: &str) -> Origin {
    Origin {
        ip: Some("10.0.0.1".into()),
        request: Some("req-1".into()),
        user_agent: Some(agent.into()),
    }
}

const FIREFOX: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:125.0) Gecko/20100101 Firefox/125.0";
const CHROME: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36";

/// Ann, with a password, and nobody else.
pub(super) async fn with_ann() -> (Services, Fakes) {
    with_ann_in(Snapshot::default(), &[]).await
}

/// Ann, with a password, in a project that starts with `snap`, holding `roles`.
pub(super) async fn with_ann_in(snap: Snapshot, roles: &[&str]) -> (Services, Fakes) {
    let (s, f) = services(snap);
    let mut ann = user("u1", "ann@example.com");
    ann.password_hash = super::hash_password(PASSWORD).await.unwrap_or_default();
    f.users.add(ann, roles);
    (s, f)
}

/// Ann signed in from two browsers: (tokens of the first, tokens of the second).
pub(super) async fn two_sessions(s: &Services) -> (super::Tokens, super::Tokens) {
    two_sessions_with(s, PASSWORD).await
}

/// Ann signed in from two browsers with `password`.
async fn two_sessions_with(s: &Services, password: &str) -> (super::Tokens, super::Tokens) {
    let a = s.auth.login("ann@example.com", password, from(FIREFOX));
    let a = a.await;
    let b = s.auth.login("ann@example.com", password, from(CHROME));
    let b = b.await;
    match (a, b) {
        (Ok(a), Ok(b)) => (a, b),
        _ => panic!("sign-in failed"),
    }
}

pub(super) async fn caller(s: &Services, access: &str) -> Result<Caller, ApiError> {
    s.auth.authenticate(Some(access), None).await
}

/// Ann signed in from two browsers: the fakes, the caller of the first session and its tokens.
pub(super) async fn ann_signed_in() -> (Services, Fakes, Caller, super::Tokens) {
    let (s, f) = with_ann().await;
    let (me, mine, _) = ann_in_two(&s).await;
    (s, f, me, mine)
}

/// Ann signed in from two browsers on `s`: the caller of the first session, its tokens and those of the second.
pub(super) async fn ann_in_two(s: &Services) -> (Caller, super::Tokens, super::Tokens) {
    let (mine, other) = two_sessions(s).await;
    let me = caller(s, &mine.access_token)
        .await
        .unwrap_or_else(|_| Caller::anon());
    (me, mine, other)
}

/// Both tokens of a session are refused: its refresh token no longer renews and its access token is not accepted.
pub(super) async fn ended(s: &Services, t: &super::Tokens) {
    let renewal = s.auth.refresh(&t.refresh_token).await;
    assert!(matches!(renewal, Err(ApiError::InvalidToken)), "renewed");
    let access = caller(s, &t.access_token).await;
    assert!(matches!(access, Err(ApiError::InvalidToken)), "accepted");
}

#[tokio::test]
async fn changing_the_password_ends_the_other_sessions_and_keeps_this_one() {
    let (s, f) = with_ann().await;
    let (me, mine, other) = ann_in_two(&s).await;
    assert!(caller(&s, &other.access_token).await.is_ok());
    // Issue #573: removing the other sessions' rows fails, and they end all the same (the raised version ends them).
    f.sessions
        .fail_delete
        .store(true, std::sync::atomic::Ordering::SeqCst);

    let done = s.auth.change_password(&me, PASSWORD, NEW_PASSWORD).await;
    let Ok(super::SessionAfterSave::Renewed(done)) = done else {
        panic!("change failed or its session ended: {done:?}")
    };

    // The other session is gone: its refresh token and its access token are refused.
    assert!(matches!(
        s.auth.refresh(&other.refresh_token).await,
        Err(ApiError::InvalidToken)
    ));
    assert!(matches!(
        caller(&s, &other.access_token).await,
        Err(ApiError::InvalidToken)
    ));
    // This session goes on: the new access token and the new refresh token work, and the
    // refresh token from before the change (a re-authentication) does not (ASVS V7.2.4).
    let again = caller(&s, &done.access_token).await;
    assert_eq!(again.map(|c| c.session).ok().flatten(), me.session);
    assert!(matches!(
        s.auth.refresh(&mine.refresh_token).await,
        Err(ApiError::InvalidToken)
    ));
    assert!(s.auth.refresh(&done.refresh.refresh_token).await.is_ok());
    // The access token made before the change is refused (the raised version).
    assert!(matches!(
        caller(&s, &mine.access_token).await,
        Err(ApiError::InvalidToken)
    ));
    // The new password signs in and the old one does not.
    assert!(s
        .auth
        .login("ann@example.com", NEW_PASSWORD, from(CHROME))
        .await
        .is_ok());
    assert!(s
        .auth
        .login("ann@example.com", PASSWORD, from(CHROME))
        .await
        .is_err());
}

#[tokio::test]
async fn a_password_change_needs_the_current_password_and_a_password_that_meets_the_rules() {
    let (s, _, me, mine) = ann_signed_in().await;
    let wrong = s
        .auth
        .change_password(&me, "not it at all", NEW_PASSWORD)
        .await;
    assert_eq!(
        wrong
            .err()
            .map(|e| e.field_errors()[0].field.clone())
            .as_deref(),
        Some("current_password")
    );
    for bad in ["short", "password1234", "aaaaaaaaaaaa", PASSWORD] {
        let r = s.auth.change_password(&me, PASSWORD, bad).await;
        assert!(r.is_err(), "{bad} should be refused");
    }
    // Nothing changed: the first access token still works.
    assert!(caller(&s, &mine.access_token).await.is_ok());
    let anon = s
        .auth
        .change_password(&Caller::anon(), PASSWORD, NEW_PASSWORD)
        .await;
    assert!(matches!(anon.err(), Some(ApiError::Forbidden)));
}

#[tokio::test]
async fn too_many_wrong_current_passwords_are_slowed_down() {
    let (s, _, me, _) = ann_signed_in().await;
    let mut last = None;
    for _ in 0..12 {
        last = s
            .auth
            .change_password(&me, "wrong wrong wrong", NEW_PASSWORD)
            .await
            .err();
    }
    assert!(
        matches!(last, Some(ApiError::TooManyAttempts(_))),
        "{last:?}"
    );
}

#[tokio::test]
async fn an_older_token_version_refuses_the_access_token_and_ends_the_session_at_its_renewal() {
    let (s, f) = with_ann().await;
    let (mine, _) = two_sessions(&s).await;
    assert!(caller(&s, &mine.access_token).await.is_ok());
    if let Ok(mut users) = f.users.users.lock() {
        users[0].token_version += 1;
    }
    assert!(matches!(
        caller(&s, &mine.access_token).await,
        Err(ApiError::InvalidToken)
    ));
    // Issue #573: the session carries the version it was made with, so its refresh token is refused too, and its row goes.
    assert!(matches!(
        s.auth.refresh(&mine.refresh_token).await,
        Err(ApiError::InvalidToken)
    ));
    let left = f.sessions.sessions.lock().map(|m| m.len()).unwrap_or(9);
    assert_eq!(left, 1, "only the other session's row is left");
    // A session made after the raise renews normally.
    let (fresh, _) = two_sessions(&s).await;
    let Ok(renewed) = s.auth.refresh(&fresh.refresh_token).await else {
        panic!("a session of the current version does not renew");
    };
    assert!(caller(&s, &renewed.access_token).await.is_ok());
}

#[tokio::test]
async fn an_administrator_setting_a_password_ends_every_session() {
    let (s, f) = with_ann().await;
    let (a, b) = two_sessions(&s).await;
    let sys = Caller::system(None);
    let patch = UserPatch {
        password: Some(NEW_PASSWORD.into()),
        ..Default::default()
    };
    assert!(s.users.update("u1", &patch, &sys).await.is_ok());
    for t in [&a, &b] {
        ended(&s, t).await;
    }
    assert!(f
        .sessions
        .sessions
        .lock()
        .map(|m| m.is_empty())
        .unwrap_or(false));
    assert!(s
        .auth
        .login("ann@example.com", NEW_PASSWORD, from(CHROME))
        .await
        .is_ok());
    // Issue #747: a second change while removing the rows fails ends both sessions all the same (the raised version).
    let (c, d) = two_sessions_with(&s, NEW_PASSWORD).await;
    f.sessions
        .fail_delete
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let again = UserPatch {
        password: Some(PASSWORD.into()),
        ..Default::default()
    };
    assert!(s.users.update("u1", &again, &sys).await.is_ok());
    for t in [&c, &d] {
        ended(&s, t).await;
    }
}

#[tokio::test]
async fn suspending_ends_every_session_and_reactivating_does_not_bring_them_back() {
    let (s, _f) = with_ann().await;
    let (a, b) = two_sessions(&s).await;
    let sys = Caller::system(None);
    let status = |v: &str| UserPatch {
        status: Some(v.into()),
        ..Default::default()
    };
    assert!(s
        .users
        .update("u1", &status("suspended"), &sys)
        .await
        .is_ok());
    for t in [&a, &b] {
        assert!(s.auth.refresh(&t.refresh_token).await.is_err());
        assert!(caller(&s, &t.access_token).await.is_err());
    }
    assert!(s.users.update("u1", &status("active"), &sys).await.is_ok());
    for t in [&a, &b] {
        assert!(s.auth.refresh(&t.refresh_token).await.is_err());
        assert!(
            caller(&s, &t.access_token).await.is_err(),
            "an old token stays dead after the account is active again"
        );
    }
    assert!(s
        .auth
        .login("ann@example.com", PASSWORD, from(FIREFOX))
        .await
        .is_ok());
}

#[test]
fn an_email_with_a_control_character_is_never_written_to_the_log() {
    // ASVS 5.0.0 V16.4.1, CWE-117: the text of a failed sign-in is logged, so it must not carry a line
    // break or an escape character that looks like an email.
    assert_eq!(super::writable("Ann@Example.com"), "ann@example.com");
    // Nor a text without an end: 254 characters are the most (issue #1860).
    let longest = format!("{}@b.co", "a".repeat(249));
    assert_eq!(super::writable(&longest), longest);
    assert!(super::writable(&format!("a{longest}")).starts_with("(not"));
    for hostile in [
        "a@b.co\u{1b}[31m",
        "a@b.co\r\nWARN forged",
        "a@b\u{7}.co",
        "a@b.co\u{85}x",
    ] {
        assert_eq!(
            super::writable(hostile),
            "(not an email address)",
            "{hostile:?}"
        );
    }
}
