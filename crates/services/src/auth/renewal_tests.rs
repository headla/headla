//! A browser that races its own session renewal (issue #418). The closest test is
//! `a_refresh_inside_the_idle_timeout_gives_a_new_token_and_the_old_one_stops` in timeout_tests.rs, which first held these
//! assertions; that file is at the 300-line limit, so they live here and use its sign-in.

use super::timeout_tests::{sign_in, with_ann, BROWSER};
use super::{OwnRaise, Renewal, Tokens, RACE_GRACE_SECS};
use crate::testing::Fakes;
use crate::Services;
use headla_core::*;
use std::sync::atomic::Ordering;

async fn session_of(s: &Services, access: &str) -> Option<String> {
    let who = s.auth.authenticate(Some(access), None).await;
    who.ok().and_then(|c| c.session)
}

/// Ann signed in and renewed her session once: (the tokens of the sign-in, the tokens of the renewal).
async fn renewed_once(s: &Services) -> (Tokens, Tokens) {
    let t = sign_in(s, true).await;
    let Ok(next) = s.auth.refresh(&t.refresh_token).await else {
        panic!("refresh failed")
    };
    (t, next)
}

fn refused(r: &ApiResult<Renewal>) -> bool {
    matches!(r, Err(ApiError::InvalidToken))
}

#[tokio::test]
async fn the_replaced_token_gives_the_same_browser_one_access_token_and_never_a_second() {
    let (s, f) = with_ann().await;
    let (t, next) = renewed_once(&s).await;
    // Another browser, a client that names none, and the API's own renewal get nothing, and they do not use up the grace.
    for other in [Some("Firefox/125.0"), Some(""), None] {
        let r = s.auth.refresh_in_browser(&t.refresh_token, other).await;
        assert!(refused(&r), "{other:?}");
    }
    assert!(matches!(
        s.auth.refresh(&t.refresh_token).await,
        Err(ApiError::InvalidToken)
    ));
    // The browser that renewed left the page while the answer with the new token was on its way: an access token of the same
    // session and no new refresh token.
    let raced = s.auth.refresh_in_browser(&t.refresh_token, BROWSER).await;
    let Ok(Renewal::Raced(access)) = raced else {
        panic!("the race was refused: {:?}", raced.err())
    };
    assert_eq!(
        session_of(&s, &access).await,
        session_of(&s, &next.access_token).await
    );
    // A second raced use, from whoever sends it, is refused: a copied cookie and `User-Agent` give one access token at most.
    let again = s.auth.refresh_in_browser(&t.refresh_token, BROWSER).await;
    assert!(refused(&again), "a second raced use");
    let kept = s
        .auth
        .refresh_in_browser(&next.refresh_token, BROWSER)
        .await;
    let Ok(Renewal::New(third)) = kept else {
        panic!("the new token does not renew")
    };
    // After the grace the replaced token is refused, used or not.
    f.sessions.advance(RACE_GRACE_SECS + 1);
    let late = s
        .auth
        .refresh_in_browser(&next.refresh_token, BROWSER)
        .await;
    assert!(refused(&late), "after the grace");
    assert!(s.auth.refresh(&third.refresh_token).await.is_ok());
}

#[tokio::test]
async fn a_renewal_of_an_ended_session_is_refused_as_expired_even_when_removing_it_fails() {
    let (s, f) = with_ann().await;
    let t = sign_in(&s, true).await;
    f.sessions.advance(24 * 3600 + 60);
    f.sessions.fail_delete.store(true, Ordering::SeqCst);
    let r = s.auth.refresh(&t.refresh_token).await;
    assert!(matches!(r, Err(ApiError::TokenExpired)), "{:?}", r.err());
    // The refused renewal brought nothing back (review of #418): the replaced token gives the same browser no access token.
    let raced = s.auth.refresh_in_browser(&t.refresh_token, BROWSER).await;
    assert!(refused(&raced), "an ended session raced");
}

// Issue #573. The closest test is `the_replaced_token_gives_the_same_browser_one_access_token_and_never_a_second` above, which sets
// up the same race; it walks the grace to its end with the token version unchanged, so a raised version would stop it half-way.
#[tokio::test]
async fn a_raised_token_version_ends_the_session_for_the_browser_renewal_and_the_race_grace() {
    let (s, f) = with_ann().await;
    let (t, next) = renewed_once(&s).await;
    if let Ok(mut users) = f.users.users.lock() {
        users[0].token_version += 1;
    }
    // Within the grace, the replaced token gives the same browser no access token after the raise.
    let raced = s.auth.refresh_in_browser(&t.refresh_token, BROWSER).await;
    assert!(refused(&raced), "a raced renewal after the raise");
    let renewed = s
        .auth
        .refresh_in_browser(&next.refresh_token, BROWSER)
        .await;
    assert!(refused(&renewed), "a browser renewal after the raise");
    let left = f.sessions.sessions.lock().map(|m| m.len()).unwrap_or(9);
    assert_eq!(left, 0, "the session's row is gone");
    let fresh = sign_in(&s, true).await;
    let again = s
        .auth
        .refresh_in_browser(&fresh.refresh_token, BROWSER)
        .await;
    assert!(matches!(again, Ok(Renewal::New(_))), "a new session renews");
    let Ok(Renewal::New(now)) = again else {
        panic!("a new session renews")
    };
    own_raises_renew_only_from_one_lower(&s, &f, &now).await;
}

/// Issue #575: Ann renews her own session (signed in as `now`) at her raised version; a raise of another person never renews
/// her session. Issue #741: only a session exactly one version below the raise is renewed.
async fn own_raises_renew_only_from_one_lower(s: &Services, f: &Fakes, now: &Tokens) {
    let Ok(ann) = s.auth.authenticate(Some(&now.access_token), None).await else {
        panic!("the renewed session is refused")
    };
    // Her own change raised her version by one (issue #741: the session renews only from exactly one lower).
    let version = f
        .users
        .users
        .lock()
        .map(|mut u| {
            u[0].token_version += 1;
            u[0].token_version
        })
        .unwrap_or(-1);
    let other = s
        .auth
        .renew_raised(&ann, OwnRaise::new("u2", version))
        .await;
    assert!(
        matches!(other, Err(ApiError::Forbidden)),
        "a raise of another person"
    );
    let own = s
        .auth
        .renew_raised(&ann, OwnRaise::new("u1", version))
        .await;
    let Ok(done) = own else {
        panic!("her own raise is refused: {:?}", own.err())
    };
    assert!(
        session_of(s, &done.access_token).await.is_some(),
        "the renewed access token works"
    );
    // The session carries the stored version now; once it is two versions behind, a raise renews nothing.
    let Ok(ann) = s.auth.authenticate(Some(&done.access_token), None).await else {
        panic!("the renewed session is refused")
    };
    let behind = f.users.users.lock().map(|mut u| {
        u[0].token_version += 2;
        u[0].token_version
    });
    let late = s
        .auth
        .renew_raised(&ann, OwnRaise::new("u1", behind.unwrap_or(-1)))
        .await;
    assert!(
        matches!(late, Err(ApiError::InvalidToken)),
        "a session two versions behind was renewed"
    );
}

/// One renewal through the gate of the address `ip`, as the token routes do it.
async fn gated(s: &Services, ip: &str, token: &str) -> ApiResult<Tokens> {
    gated_from(s, Some(ip), token).await
}

/// [`gated`] from the address `ip`, `None` when the request had no known address.
async fn gated_from(s: &Services, ip: Option<&str>, token: &str) -> ApiResult<Tokens> {
    s.auth.renewal_gate(ip).await?.refresh(token).await
}

/// One renewal of the web admin's cookie through the gate of the address `ip`, from the browser that signed in.
async fn gated_cookie(s: &Services, ip: &str, token: &str) -> ApiResult<Renewal> {
    let gate = s.auth.renewal_gate(Some(ip)).await?;
    gate.refresh_in_browser(token, BROWSER).await
}

/// Issue #751: real tokens refused for what happened to their session, all from the address `ip`. Each is refused, and none may
/// count: the caller then makes the address's free unknown tokens and checks that the lock comes only after them.
async fn known_tokens_refused(s: &Services, f: &Fakes, ip: &str) {
    // A cookie a renewal replaced, sent after the grace.
    let (late, _) = renewed_once(s).await;
    f.sessions.advance(RACE_GRACE_SECS + 1);
    let r = gated_cookie(s, ip, &late.refresh_token).await;
    assert!(refused(&r), "a replaced cookie after the grace");
    // A second raced use of a replaced cookie, as another tab sends it.
    let (raced, _) = renewed_once(s).await;
    let first = gated_cookie(s, ip, &raced.refresh_token).await;
    assert!(
        matches!(first, Ok(Renewal::Raced(_))),
        "the first raced use"
    );
    let again = gated_cookie(s, ip, &raced.refresh_token).await;
    assert!(refused(&again), "a second raced use");
    // Issue #853: a cookie two renewals old (a stale tab, a restored browser profile).
    let (stale, next) = renewed_once(s).await;
    assert!(s.auth.refresh(&next.refresh_token).await.is_ok());
    assert!(refused(&gated_cookie(s, ip, &stale.refresh_token).await));
    // Sessions ended by a raise of the person's version (a role change), by the API's renewal and by the cookie; issue #853: each
    // is sent again, as a second tab or a client that retries does, after the first refusal removed the session.
    let (body, cookie) = (sign_in(s, true).await, sign_in(s, true).await);
    f.users.users.lock().expect("the fake's people")[0].token_version += 1;
    for n in 0..2 {
        let r = gated(s, ip, &body.refresh_token).await;
        assert!(
            matches!(r, Err(ApiError::InvalidToken)),
            "{n}: {:?}",
            r.err()
        );
        assert!(refused(&gated_cookie(s, ip, &cookie.refresh_token).await));
    }
}

// Issue #627. The closest test is `a_renewal_of_an_ended_session_is_refused_as_expired_even_when_removing_it_fails` above, which
// ends a session the same way; it checks the expired answer with no gate, and the count needs a run of unknown tokens after it.
// Issue #751 adds replaced and version-ended tokens to the tokens that count nothing.
#[tokio::test]
async fn an_ended_session_and_a_right_token_count_nothing_and_a_right_token_clears_nothing() {
    let (s, f) = with_ann().await;
    let ended = sign_in(&s, true).await;
    f.sessions.advance(24 * 3600 + 60);
    let r = gated(&s, "10.0.0.1", &ended.refresh_token).await;
    assert!(matches!(r, Err(ApiError::TokenExpired)), "{:?}", r.err());
    known_tokens_refused(&s, &f, "10.0.0.1").await;
    // One guess less than the address may try: the right token takes the last free attempt and gives it back (issue #749).
    for n in 0..PER_IP.free - 1 {
        let r = gated(&s, "10.0.0.1", &format!("guess {n}")).await;
        assert!(matches!(r, Err(ApiError::InvalidToken)), "guess {n}");
    }
    let right = sign_in(&s, true).await;
    let renewed = gated(&s, "10.0.0.1", &right.refresh_token).await;
    let Ok(next) = renewed else {
        panic!("a right token was refused: {:?}", renewed.err())
    };
    let last = gated(&s, "10.0.0.1", "one guess more").await;
    assert!(
        matches!(last, Err(ApiError::InvalidToken)),
        "the last free guess is still looked up"
    );
    let locked = gated(&s, "10.0.0.1", &next.refresh_token).await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "the right token cleared nothing"
    );
    assert!(
        gated(&s, "10.0.0.2", &next.refresh_token).await.is_ok(),
        "another address"
    );
    // Requests with no known address share one key with the stricter limit of a person.
    for n in 0..PER_EMAIL.free {
        let r = gated_from(&s, None, &format!("unknown {n}")).await;
        assert!(matches!(r, Err(ApiError::InvalidToken)), "unknown {n}");
    }
    let shared = gated_from(&s, None, "one more").await;
    assert!(
        matches!(shared, Err(ApiError::TooManyAttempts(_))),
        "no address: locked at the stricter limit: {:?}",
        shared.err()
    );
}

/// Review of issue #749: a client that disconnects during the look-up drops its gate, and a dropped gate counts nothing (on
/// main a cancelled request counted nothing either). Closest test:
/// `an_ended_session_and_a_right_token_count_nothing_and_a_right_token_clears_nothing` above, which counts gates that end with
/// an answer; it is at the function length limit, and dropped gates need their own run past the address's free number.
#[tokio::test]
async fn a_dropped_gate_counts_nothing() {
    let (s, _f) = with_ann().await;
    for ip in [Some("10.0.0.3"), None] {
        for n in 0..PER_IP.free * 2 {
            let gate = s.auth.renewal_gate(ip).await;
            assert!(
                gate.is_ok(),
                "{ip:?} gate {n} was refused: {:?}",
                gate.err()
            );
        }
    }
    let right = sign_in(&s, true).await;
    let renewed = gated(&s, "10.0.0.3", &right.refresh_token).await;
    assert!(renewed.is_ok(), "{:?}", renewed.err());
}
