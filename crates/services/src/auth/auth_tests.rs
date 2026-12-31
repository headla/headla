//! Sign-in, refresh and bearer tokens with fake repositories, the one failure
//! answer for every cause, equal timing and the rate limit.

use crate::testing::{actions, from, services, Fakes};
use crate::Services;
use headla_core::*;
use std::time::{Duration, Instant};

/// Services with Ann (active) and Sam (suspended), both with the password "open sesame".
async fn with_people() -> (Services, Fakes) {
    let people = [
        ("u1", "ann@example.com", "active"),
        ("u2", "sam@example.com", "suspended"),
    ];
    crate::testing::with_people("open sesame", &people).await
}

#[tokio::test]
async fn sign_in_refresh_and_tokens() {
    let (s, _f) = with_people().await;
    let Ok(t) = s
        .auth
        .login("ANN@example.com", "open sesame", from("1.2.3.4"))
        .await
    else {
        panic!("sign-in failed");
    };
    assert_eq!(t.expires, ACCESS_TOKEN_TTL_MS);
    let who = s.auth.authenticate(Some(&t.access_token), None).await.ok();
    assert!(s.auth.may_be_somebody(Some(&t.access_token)));
    assert_eq!(
        who.as_ref().and_then(|c| c.user.clone()).as_deref(),
        Some("u1")
    );
    assert_eq!(
        who.map(|c| c.roles),
        Some(vec![AUTHENTICATED_ROLE.to_string()])
    );
    assert!(s.auth.refresh(&t.refresh_token).await.is_ok());
    // A refresh token works once.
    assert!(matches!(
        s.auth.refresh(&t.refresh_token).await,
        Err(ApiError::InvalidToken)
    ));
    assert!(s.auth.logout("never issued").await.is_err());
}

#[tokio::test]
async fn every_sign_in_failure_gives_the_same_answer() {
    let (s, _f) = with_people().await;
    let tries = [
        ("nobody@example.com", "open sesame"),
        ("ann@example.com", "not it"),
        ("sam@example.com", "open sesame"),
        ("sam@example.com", "not it"),
    ];
    for (i, (email, password)) in tries.into_iter().enumerate() {
        let r = s
            .auth
            .login(email, password, from(&format!("1.1.1.{i}")))
            .await;
        let e = r.err().unwrap_or(ApiError::forbidden());
        assert_eq!(e, ApiError::InvalidCredentials, "{email}");
        assert_eq!(e.public_message(), "Incorrect email or password.");
        assert_eq!(e.status(), 401);
    }
}

#[tokio::test]
async fn the_real_reason_is_in_the_activity_list_but_never_the_password() {
    let (s, f) = with_people().await;
    let _ = s
        .auth
        .login("nobody@example.com", "secret-one", from("1.1.1.1"))
        .await;
    let _ = s
        .auth
        .login("ann@example.com", "secret-two", from("1.1.1.1"))
        .await;
    let _ = s
        .auth
        .login("sam@example.com", "open sesame", from("1.1.1.1"))
        .await;
    // Someone typed a password into the email box: it is not written down.
    let _ = s.auth.login("hunter2 hunter2", "x", from("1.1.1.1")).await;
    assert_eq!(
        actions(&f.log),
        vec![
            "login_failed users ",
            "login_failed users u1",
            "login_failed users u2",
            "login_failed users "
        ]
    );
    let log = f.log.lock().map(|l| l.clone()).unwrap_or_default();
    let reasons: Vec<String> = log
        .iter()
        .map(|a| a.after.clone().unwrap_or_default()["reason"].to_string())
        .collect();
    assert_eq!(
        reasons,
        vec![
            "\"unknown_email\"",
            "\"wrong_password\"",
            "\"account_not_active\"",
            "\"unknown_email\""
        ]
    );
    let text = format!("{log:?}");
    for secret in ["secret-one", "secret-two", "hunter2"] {
        assert!(!text.contains(secret), "{secret} was written down");
    }
    assert_eq!(log[1].user.as_deref(), Some("u1"));
    assert_eq!(log[1].ip.as_deref(), Some("1.1.1.1"));
    assert_eq!(log[1].request.as_deref(), Some("req-1"));
}

/// The middle time of `n` failed sign-ins for each of `kinds` (email, password). The kinds take turns, so a change in
/// the load of the machine hits all of them alike (issue #1130).
async fn typical(s: &Services, kinds: &[(&str, &str)], n: usize) -> Vec<Duration> {
    let mut times = vec![vec![]; kinds.len()];
    for i in 0..n {
        for (k, (email, password)) in kinds.iter().enumerate() {
            let started = Instant::now();
            let answer = s
                .auth
                .login(email, password, from(&format!("2.2.{k}.{i}")))
                .await;
            times[k].push(started.elapsed());
            // A try that the lock refuses hashes nothing, so its time must not count (issue #1196).
            assert_eq!(
                answer.err(),
                Some(ApiError::InvalidCredentials),
                "{email}, try {i}"
            );
        }
    }
    times
        .into_iter()
        .map(|mut t| {
            t.sort();
            t[t.len() / 2]
        })
        .collect()
}

#[tokio::test]
async fn an_unknown_email_takes_as_long_as_a_wrong_password() {
    let (s, _f) = with_people().await;
    // Warm up: the first Argon2 call also builds the dummy hash. Its own email, so it uses up no try of a measured one.
    let _ = s
        .auth
        .login("warmup@example.com", "x", from("9.9.9.9"))
        .await;
    let kinds = [
        ("nobody@example.com", "not it"),
        ("ann@example.com", "not it"),
        ("sam@example.com", "open sesame"),
    ];
    let t = typical(&s, &kinds, 5).await;
    let slowest = t.iter().max().copied().unwrap_or_default();
    let fastest = t.iter().min().copied().unwrap_or_default();
    // The same Argon2id work every time; the tolerance allows for a busy machine.
    assert!(
        fastest * 2 >= slowest,
        "unknown {:?}, wrong {:?}, suspended {:?}",
        t[0],
        t[1],
        t[2]
    );
}

#[tokio::test]
async fn too_many_wrong_passwords_lock_the_email_for_everyone_with_a_wait_time() {
    let (s, _f) = with_people().await;
    for i in 0..PER_EMAIL.free {
        let r = s
            .auth
            .login("ann@example.com", "not it", from(&format!("3.3.3.{i}")))
            .await;
        assert_eq!(r.err(), Some(ApiError::InvalidCredentials), "try {i}");
    }
    // Now even the right password from a new address has to wait.
    let locked = s
        .auth
        .login("ann@example.com", "open sesame", from("3.3.4.4"))
        .await;
    let Some(e) = locked.err() else {
        panic!("the lock did not hold");
    };
    assert_eq!(e.status(), 429);
    assert_eq!(
        e.public_message(),
        "Too many attempts. Try again in 1 minute."
    );
    // An unknown email is locked after the same tries, so a lock proves nothing about an account.
    for i in 0..PER_EMAIL.free {
        let from_here = from(&format!("3.3.5.{i}"));
        let _ = s.auth.login("ghost@example.com", "x", from_here).await;
    }
    let ghost = s
        .auth
        .login("ghost@example.com", "x", from("3.3.6.6"))
        .await;
    assert_eq!(ghost.err().map(|e| e.status()), Some(429));
    // A rejection that took no attempt before (the provider callback) counts on the same counters with the same lock
    // (issue #831): the free-th one locks, as the free-th wrong password does.
    for i in 0..PER_EMAIL.free {
        let from_here = from(&format!("3.3.7.{i}"));
        s.auth
            .rejected("account_not_active", "sam@example.com", None, &from_here)
            .await;
    }
    let sam = s
        .auth
        .login("sam@example.com", "open sesame", from("3.3.8.8"))
        .await;
    assert_eq!(sam.err().map(|e| e.status()), Some(429));
}

#[tokio::test]
async fn bearer_tokens() {
    let (s, _f) = services(Snapshot::default());
    let anon = s.auth.authenticate(None, Some("9.9.9.9".into())).await.ok();
    assert_eq!(
        anon.map(|c| (c.user, c.ip)),
        Some((None, Some("9.9.9.9".into())))
    );
    assert!(matches!(
        s.auth.authenticate(Some("not-a-token"), None).await,
        Err(ApiError::InvalidToken)
    ));
    assert!(matches!(
        s.auth.authenticate(Some("hla_unknown"), None).await,
        Err(ApiError::InvalidToken)
    ));
    // Only a look-up tells whose API token it is; any other token is signed by this server or nobody's (issue #1861).
    assert!(s.auth.may_be_somebody(Some("hla_unknown")));
    for nobody in [None, Some(""), Some("not-a-token")] {
        assert!(!s.auth.may_be_somebody(nobody), "{nobody:?}");
    }
}

/// The origin of a request names the address the limits count and makes the caller of a person (issue #531 moved both).
/// The closest test is `bearer_tokens`, which reads the address of a caller made from a token; an origin is made by the
/// API from the request, not by a token, so that test cannot be extended to it.
#[test]
fn an_origin_names_its_address_and_makes_the_caller_of_a_person() {
    let here = from("10.0.0.7");
    assert_eq!(here.ip_or_unknown(), "10.0.0.7");
    assert_eq!(super::Origin::default().ip_or_unknown(), "unknown");
    let who = here.caller_for("u1");
    assert_eq!(
        (who.user, who.ip, who.request),
        (
            Some("u1".to_string()),
            Some("10.0.0.7".to_string()),
            Some("req-1".to_string())
        )
    );
}
