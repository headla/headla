//! Turning two-factor sign-in on or off ends every other session of the person and renews the one that made the change
//! (issue #781, ASVS 5.0.0 V7.4.3), through the real router and PostgreSQL. The first test here was
//! `a_two_factor_change_can_end_the_other_sessions_and_a_re_authentication_replaces_the_refresh_token` in session_timeouts.rs,
//! moved here because that file reached the 300-line limit, and split into an "on" and an "off" test built on shared helpers,
//! so that each stays under the 50-line function limit (#894, #896). When renewing the session fails after the change is
//! saved, the answer says `session: "ended"` (#896); the closest tests of that are in saved_change_session.rs, which is near
//! the 300-line limit, so these use its session store that refuses the renewal from here.

mod common;

use common::stuck_sessions::{services_over, StuckSessions};
use common::{code, login, login_with, me, next_code, refresh, send, sign_in, turn_on, Services};
use headla_testkit::{with_env, Env, EDITOR_PW, PUBLIC_URL};
use serde_json::{json, Value};
use std::sync::Arc;

/// A password the editor may keep without two-factor sign-in (15 characters or more; the demo password is short).
const LONG: &str = "a long editor passphrase";

/// A session of the editor signed in with a code (two-factor sign-in is on): its access and refresh tokens.
async fn signed_with_code(
    s: &Services,
    env: &Env,
    (password, secret): (&str, &str),
) -> common::Signed {
    let a = login_with(
        s,
        "editor@example.com",
        password,
        &next_code(env, secret).await,
    )
    .await;
    assert_eq!(a.status, 200, "{}", a.body);
    tokens(&a.body["data"])
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

/// The access and refresh tokens an answer holds.
fn tokens(v: &Value) -> common::Signed {
    common::Signed {
        access: text(v, "access_token"),
        refresh: text(v, "refresh_token"),
    }
}

/// Turns two-factor sign-in on for the session holding `access`, sending `end_other_sessions: false` as an older client may
/// (the server ignores it, #894). Returns the secret and the answer's `data`.
async fn turn_on_as_older_client(s: &Services, env: &Env, access: &str) -> (String, Value) {
    let setup = send(s, "POST", "/auth/2fa/setup", Some(access), Value::Null).await;
    let secret = text(&setup.body["data"], "secret");
    let body = json!({"code": next_code(env, &secret).await, "end_other_sessions": false});
    let on = change(s, "/auth/2fa/enable", access, body).await;
    assert_eq!(
        on["recovery_codes"].as_array().map(Vec::len),
        Some(10),
        "{on}"
    );
    (secret, on)
}

/// The editor with two-factor sign-in on and the long password, signed in with `access`: (secret, new access token).
async fn on_with_long_password(s: &Services, mut access: String) -> (String, String) {
    let (secret, _) = turn_on(s, &mut access).await;
    let body = json!({"current_password": EDITOR_PW, "new_password": LONG});
    let changed = change(s, "/auth/password/change", &access, body).await;
    (secret, text(&changed, "access_token"))
}

/// Sends a change with the session's access token, expects 200, and returns the answer's `data`.
async fn change(s: &Services, path: &str, access: &str, body: Value) -> Value {
    let answer = send(s, "POST", path, Some(access), body).await;
    assert_eq!(answer.status, 200, "{path}: {}", answer.body);
    answer.body["data"].clone()
}

/// The session behind `refresh` was ended: a renewal is refused as an unknown token.
async fn assert_ended(s: &Services, refresh_token: &str) {
    let ended = refresh(s, refresh_token).await;
    let got = (ended.status, code(&ended));
    assert_eq!(
        got,
        (401, json!("INVALID_TOKEN")),
        "the other session ended"
    );
}

/// Both tokens from before a change are refused.
async fn assert_dead(s: &Services, old: &common::Signed, why: &str) {
    assert_eq!(
        me(s, &old.access).await.status,
        401,
        "the access token {why}"
    );
    assert_eq!(
        refresh(s, &old.refresh).await.status,
        401,
        "the refresh token {why}"
    );
}

/// The new tokens work; returns the refresh token that replaced them on renewal.
async fn assert_live(s: &Services, new: &common::Signed) -> String {
    assert_eq!(
        me(s, &new.access).await.status,
        200,
        "the new access token works"
    );
    let renewal = refresh(s, &new.refresh).await;
    assert_eq!(
        renewal.status, 200,
        "the new refresh token renews: {}",
        renewal.body
    );
    let replaced = text(&renewal.body["data"], "refresh_token");
    assert!(!replaced.is_empty(), "{}", renewal.body);
    replaced
}

/// The services over a session store whose renewals can be made to find no row, and its switch.
fn stuck_services(env: &Env) -> (Services, Arc<StuckSessions>) {
    let stuck = StuckSessions::over(env.repos.sessions.clone());
    let mut repos = env.repos.clone();
    repos.sessions = stuck.clone();
    (Arc::new(services_over(env, repos, PUBLIC_URL)), stuck)
}

/// Turning two-factor sign-in on ends every other session of the person, even when an older client asks not to, and renews
/// the one that made the change: its tokens from before stop working and the answer carries new ones (#781, #894, ASVS 5.0.0
/// V7.4.3). New recovery codes with the option then end a session made since and replace this session's refresh token.
#[tokio::test]
async fn turning_two_factor_on_ends_the_other_sessions_and_renews_this_one() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let mine = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let other = sign_in(&s, "editor@example.com", EDITOR_PW, "Firefox/125.0").await;
        let (secret, on) = turn_on_as_older_client(&s, &env, &mine.access).await;
        assert_ended(&s, &other.refresh).await;
        assert_eq!(me(&s, &other.access).await.status, 401);
        assert_dead(&s, &mine, "from before the change is refused").await;
        let now = tokens(&on["session"]);
        // A renewal replaces the refresh token: the replacement is the live one checked below.
        let renewed = assert_live(&s, &now).await;
        // New recovery codes (password and code) with the option: a session made since goes, the token is replaced.
        let since = signed_with_code(&s, &env, (EDITOR_PW, &secret)).await;
        let typed = next_code(&env, &secret).await;
        let proof = json!({"password": EDITOR_PW, "code": typed, "end_other_sessions": true});
        change(&s, "/auth/2fa/codes", &now.access, proof).await;
        // (its access token is enough: failed renewals count against the address's limit)
        assert_eq!(
            me(&s, &since.access).await.status,
            401,
            "the other session is out"
        );
        assert_eq!(me(&s, &now.access).await.status, 200, "this one stays");
        let old = refresh(&s, &renewed).await;
        assert_eq!(old.status, 401, "the refresh token from before is dead");
    })
    .await;
}

// The closest test is `turning_two_factor_on_ends_the_other_sessions_and_renews_this_one` above; it cannot be extended, because
// together the two ran past the 50-line limit, and the issue lists an "on" and an "off" test (#894, #896).
#[tokio::test]
async fn turning_two_factor_off_ends_the_other_sessions_and_renews_this_one() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let mine = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let (secret, access) = on_with_long_password(&s, mine.access).await;
        let since = signed_with_code(&s, &env, (LONG, &secret)).await;
        let held = signed_with_code(&s, &env, (LONG, &secret)).await;
        // Asking not to end the others (ignored): a session made since ends all the same, and this one is renewed.
        let typed = next_code(&env, &secret).await;
        let proof = json!({"password": LONG, "code": typed, "end_other_sessions": false});
        let off = change(&s, "/auth/2fa/disable", &held.access, proof).await;
        assert_live(&s, &tokens(&off)).await;
        assert_ended(&s, &since.refresh).await;
        let out = me(&s, &access).await.status;
        assert_eq!(out, 401, "another session from before the change is out");
        assert_dead(&s, &held, "from before the change is refused").await;
    })
    .await;
}

// The closest test is `a_password_change_whose_renewal_fails_answers_saved_with_an_ended_session` in saved_change_session.rs;
// it cannot be extended, because it changes the password, and that file is near the 300-line limit.
#[tokio::test]
async fn turning_two_factor_on_whose_renewal_fails_answers_the_codes_with_an_ended_session() {
    with_env(true, |env| async move {
        let (s, stuck) = stuck_services(&env);
        let mine = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let setup = send(
            &s,
            "POST",
            "/auth/2fa/setup",
            Some(&mine.access),
            Value::Null,
        )
        .await;
        let typed = next_code(&env, &text(&setup.body["data"], "secret")).await;
        stuck.stick();
        let on = send(
            &s,
            "POST",
            "/auth/2fa/enable",
            Some(&mine.access),
            json!({"code": typed}),
        )
        .await;
        assert_eq!(
            on.status, 200,
            "a saved change is not an error: {}",
            on.body
        );
        assert_eq!(on.body["data"]["session"], json!("ended"), "{}", on.body);
        assert_eq!(
            on.header("cache-control"),
            ["no-store"],
            "one header (#889)"
        );
        let codes = on.body["data"]["recovery_codes"].as_array().map(Vec::len);
        assert_eq!(codes, Some(10), "{}", on.body);
        assert_eq!(me(&s, &mine.access).await.status, 401, "the session ended");
        assert_eq!(refresh(&s, &mine.refresh).await.status, 401);
        let plain = login(&s, "editor@example.com", EDITOR_PW).await;
        let got = code(&plain);
        assert_eq!(
            got,
            json!("SECOND_FACTOR_REQUIRED"),
            "it was turned on: {}",
            plain.body
        );
    })
    .await;
}

// The closest test is `turning_two_factor_on_whose_renewal_fails_answers_the_codes_with_an_ended_session` above; it cannot be
// extended, because turning it off needs it on and a long password first, which would take it past the 50-line limit.
#[tokio::test]
async fn turning_two_factor_off_whose_renewal_fails_answers_saved_with_an_ended_session() {
    with_env(true, |env| async move {
        let (s, stuck) = stuck_services(&env);
        let mine = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let (secret, access) = on_with_long_password(&s, mine.access).await;
        let proof = json!({"password": LONG, "code": next_code(&env, &secret).await});
        stuck.stick();
        let off = send(&s, "POST", "/auth/2fa/disable", Some(&access), proof).await;
        assert_eq!(
            off.status, 200,
            "a saved change is not an error: {}",
            off.body
        );
        assert_eq!(
            off.body["data"],
            json!({"session": "ended"}),
            "{}",
            off.body
        );
        assert_eq!(me(&s, &access).await.status, 401, "the session ended");
        let plain = login(&s, "editor@example.com", LONG).await;
        assert_eq!(plain.status, 200, "it was turned off: {}", plain.body);
    })
    .await;
}
