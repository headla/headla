//! Session timeouts, enforced on the server (OWASP Session Management Cheat Sheet, "Session
//! Expiration"; ASVS 5.0.0 V7.3.1 and V7.3.2): an idle timeout, an absolute timeout that
//! activity and refreshing do not move, a shorter absolute timeout without "Keep me signed
//! in", and the replacement of a refresh token after a re-authentication (V7.2.4). The tests
//! move the fake session clock; the settings are the defaults: 24 hours idle, 30 days
//! absolute, 12 hours without "Keep me signed in".

use super::{Origin, SignInRequest, Tokens};
use crate::testing::{services, user, Fakes};
use crate::Services;
use headla_core::*;

const PASSWORD: &str = "open sesame please";
const HOUR: i64 = 3600;

fn from() -> Origin {
    Origin {
        ip: Some("10.0.0.1".into()),
        request: None,
        user_agent: Some("curl/8.4.0".into()),
    }
}

pub(super) async fn with_ann() -> (Services, Fakes) {
    let (s, f) = services(Snapshot::default());
    let mut ann = user("u1", "ann@example.com");
    ann.password_hash = super::hash_password(PASSWORD).await.unwrap_or_default();
    f.users.add(ann, &[]);
    (s, f)
}

pub(super) async fn sign_in(s: &Services, remember: bool) -> Tokens {
    let request = SignInRequest {
        email: "ann@example.com",
        password: PASSWORD,
        otp: None,
        remember,
    };
    match s.auth.sign_in(request, from()).await {
        Ok(t) => t,
        Err(e) => panic!("sign-in failed: {e:?}"),
    }
}

async fn alive(s: &Services, t: &Tokens) -> bool {
    s.auth
        .authenticate(Some(&t.access_token), None)
        .await
        .is_ok()
}

#[tokio::test]
async fn a_session_without_activity_for_the_idle_timeout_ends_and_its_refresh_token_with_it() {
    let (s, f) = with_ann().await;
    let t = sign_in(&s, true).await;
    f.sessions.advance(24 * HOUR + 60);
    assert!(
        !alive(&s, &t).await,
        "the access token is refused although it has not expired"
    );
    let again = s.auth.refresh(&t.refresh_token).await;
    assert!(
        matches!(again, Err(ApiError::TokenExpired)),
        "{:?}",
        again.err()
    );
}

#[tokio::test]
async fn activity_keeps_a_session_inside_the_idle_timeout() {
    let (s, f) = with_ann().await;
    let t = sign_in(&s, true).await;
    for _ in 0..4 {
        f.sessions.advance(20 * HOUR);
        assert!(alive(&s, &t).await, "20 hours since the last request");
    }
    // 80 hours after sign-in, never idle for a day.
    f.sessions.advance(25 * HOUR);
    assert!(!alive(&s, &t).await, "then 25 hours of silence");
}

#[tokio::test]
async fn a_refresh_inside_the_idle_timeout_gives_a_new_token_and_the_old_one_stops() {
    let (s, f) = with_ann().await;
    let t = sign_in(&s, true).await;
    f.sessions.advance(23 * HOUR);
    let Ok(next) = s.auth.refresh(&t.refresh_token).await else {
        panic!("refresh failed")
    };
    assert!(matches!(
        s.auth.refresh(&t.refresh_token).await,
        Err(ApiError::InvalidToken)
    ));
    assert_eq!(next.refresh_secs, 24 * HOUR, "the idle timeout again");
    // What the browser that renewed may still do with the replaced token (issue #418) is in renewal_tests.rs.
}

/// The `User-Agent` the sessions of these tests were made with (see `from`).
pub(super) const BROWSER: Option<&str> = Some("curl/8.4.0");

#[tokio::test]
async fn the_absolute_timeout_ends_a_session_however_active_it_is_and_refreshing_does_not_move_it()
{
    let (s, f) = with_ann().await;
    let mut t = sign_in(&s, true).await;
    // Busy every 20 hours for 29 days: refreshing each time, so never idle.
    for _ in 0..34 {
        f.sessions.advance(20 * HOUR);
        assert!(alive(&s, &t).await);
        t = match s.auth.refresh(&t.refresh_token).await {
            Ok(n) => n,
            Err(e) => panic!("refresh failed: {e:?}"),
        };
    }
    // 34 * 20 h = 28 days and 8 hours. Two more steps reach day 30.
    f.sessions.advance(20 * HOUR);
    let near = s.auth.refresh(&t.refresh_token).await;
    let Ok(near) = near else {
        panic!("refresh failed: {:?}", near.err())
    };
    assert!(
        near.refresh_secs < 24 * HOUR,
        "the last refresh token only lasts to the absolute end"
    );
    f.sessions.advance(20 * HOUR);
    assert!(!alive(&s, &near).await, "past 30 days");
    assert!(matches!(
        s.auth.refresh(&near.refresh_token).await,
        Err(ApiError::TokenExpired)
    ));
}

#[tokio::test]
async fn without_keep_me_signed_in_the_session_ends_after_twelve_hours() {
    let (s, f) = with_ann().await;
    let short = sign_in(&s, false).await;
    let long = sign_in(&s, true).await;
    assert!(!short.persistent && long.persistent);
    assert_eq!(
        short.refresh_secs,
        12 * HOUR,
        "the refresh token never outlives the session"
    );
    f.sessions.advance(11 * HOUR);
    assert!(alive(&s, &short).await && alive(&s, &long).await);
    f.sessions.advance(2 * HOUR);
    assert!(!alive(&s, &short).await, "13 hours");
    assert!(alive(&s, &long).await, "the other session is untouched");
    assert!(matches!(
        s.auth.refresh(&short.refresh_token).await,
        Err(ApiError::TokenExpired)
    ));
    assert!(s.auth.refresh(&long.refresh_token).await.is_ok());
}

#[tokio::test]
async fn the_timeouts_come_from_the_settings() {
    let (s, f) = with_ann().await;
    let patch = SettingsPatch::from_json(&serde_json::json!({
        "session_idle_hours": 2, "session_absolute_days": 2, "session_unremembered_hours": 1
    }));
    let Ok(patch) = patch else {
        panic!("bad patch")
    };
    assert!(s
        .settings
        .update(&patch, &Caller::system(None))
        .await
        .is_ok());
    let t = sign_in(&s, true).await;
    assert_eq!(t.refresh_secs, 2 * HOUR);
    f.sessions.advance(HOUR + 1800);
    assert!(alive(&s, &t).await);
    f.sessions.advance(2 * HOUR + 60);
    assert!(
        !alive(&s, &t).await,
        "idle for more than the 2 hours that were set"
    );
    let short = sign_in(&s, false).await;
    assert_eq!(short.refresh_secs, HOUR);
}

#[tokio::test]
async fn re_authenticating_replaces_the_refresh_token_of_the_same_session() {
    let (s, _f) = with_ann().await;
    let t = sign_in(&s, true).await;
    let me = s
        .auth
        .authenticate(Some(&t.access_token), None)
        .await
        .unwrap_or_else(|_| Caller::anon());
    let Ok(rotated) = s.auth.rotate_session(&me).await else {
        panic!("not rotated")
    };
    assert_ne!(rotated.refresh_token, t.refresh_token);
    assert!(rotated.persistent);
    assert!(matches!(
        s.auth.refresh(&t.refresh_token).await,
        Err(ApiError::InvalidToken)
    ));
    assert!(
        alive(&s, &t).await,
        "the session and its access token go on"
    );
    let Ok(next) = s.auth.refresh(&rotated.refresh_token).await else {
        panic!("the new token does not work")
    };
    let after = s.auth.authenticate(Some(&next.access_token), None).await;
    assert_eq!(after.ok().and_then(|c| c.session), me.session);
    assert!(s.auth.rotate_session(&Caller::anon()).await.is_err());
    // A re-authentication leaves no grace (issue #418): the token the renewal replaced is refused at once, also for the browser.
    assert!(s.auth.rotate_session(&me).await.is_ok());
    let replaced = s
        .auth
        .refresh_in_browser(&rotated.refresh_token, BROWSER)
        .await;
    assert!(matches!(replaced, Err(ApiError::InvalidToken)));
}

#[tokio::test]
async fn ending_the_other_sessions_keeps_this_one() {
    let (s, _f) = with_ann().await;
    let (a, b, c) = (
        sign_in(&s, true).await,
        sign_in(&s, true).await,
        sign_in(&s, true).await,
    );
    let me = s
        .auth
        .authenticate(Some(&b.access_token), None)
        .await
        .unwrap_or_else(|_| Caller::anon());
    assert_eq!(s.sessions.end_others(&me).await.ok(), Some(2));
    assert!(alive(&s, &b).await);
    assert!(!alive(&s, &a).await && !alive(&s, &c).await);
    assert!(s.auth.refresh(&a.refresh_token).await.is_err());
    assert!(s.sessions.end_others(&Caller::anon()).await.is_err());
}
