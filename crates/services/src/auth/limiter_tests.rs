//! Tests of the sign-in rate limit (`limiter.rs`) and of `Limiter::attempt`, the one way signed-in proofs count and clear.

use super::*;

#[path = "limiter_store_tests.rs"]
mod store;

fn limiter(per_minute: u32) -> Limiter {
    let cache = Arc::new(Cache::new("redis://127.0.0.1:1", "headla:test:limit:"));
    Limiter::with_flood_limit(cache, per_minute)
}

#[tokio::test]
async fn an_email_is_locked_after_its_free_failures_whoever_asks() {
    let l = limiter(1000);
    for i in 0..PER_EMAIL.free {
        // Each try comes from another address, so only the email counts.
        let ip = format!("10.0.0.{i}");
        assert!(l.check(&ip, "ann@example.com").await.is_ok(), "try {i}");
        l.failed(&ip, "ann@example.com").await;
    }
    l.failed("10.0.0.99", "ann@example.com").await;
    let locked = l.check("10.0.1.1", "Ann@Example.com ").await;
    assert!(matches!(locked, Err(ApiError::TooManyAttempts(s)) if (1..=60).contains(&s)));
    assert!(l.check("10.0.1.1", "bob@example.com").await.is_ok());
}

/// Issue #750. Closest test: `an_email_is_locked_after_its_free_failures_whoever_asks`, which changes address on purpose so
/// only the email counts; here every address of one IPv6 /64 must count as one, for the failures and the flood guard alike.
#[tokio::test]
async fn the_addresses_of_one_ipv6_64_share_the_sign_in_counter_and_the_flood_guard() {
    let l = limiter(1000);
    for i in 0..=PER_IP.free {
        l.failed(
            &format!("2001:db8:1:2::{i:x}"),
            &format!("u{i}@example.com"),
        )
        .await;
    }
    let locked = l.check("2001:db8:1:2:ffff::9", "new@example.com").await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "{locked:?}"
    );
    assert!(l.check("2001:db8:1:3::1", "new@example.com").await.is_ok());
    let flood = limiter(1);
    assert!(flood
        .check("2001:db8:9:9::1", "a@example.com")
        .await
        .is_ok());
    let second = flood.check("2001:db8:9:9::2", "b@example.com").await;
    assert!(
        matches!(second, Err(ApiError::TooManyAttempts(_))),
        "{second:?}"
    );
}

#[tokio::test]
async fn an_address_alone_is_locked_after_the_free_failures_of_its_policy_and_no_flood_guard_counts(
) {
    // Issue #627: a flood limit of 1 a minute would refuse the second check if it counted here.
    let l = limiter(1);
    for (ip, policy) in [("10.0.0.1", PER_IP), ("unknown", PER_EMAIL)] {
        for _ in 0..=policy.free {
            assert!(l.check_address("renewal", ip).await.is_ok(), "{ip}");
            l.failed_address("renewal", ip, policy).await;
        }
        let locked = l.check_address("renewal", ip).await;
        assert!(
            matches!(locked, Err(ApiError::TooManyAttempts(s)) if (1..=60).contains(&s)),
            "{ip}"
        );
    }
    assert!(l.check_address("renewal", "10.0.0.2").await.is_ok());
    assert!(
        l.check_in(SIGN_IN, "10.0.0.1", "ann@example.com")
            .await
            .is_ok(),
        "sign-in keeps its own count"
    );
}

#[tokio::test]
async fn each_failure_after_the_lock_doubles_it() {
    let l = limiter(1000);
    for _ in 0..=PER_EMAIL.free {
        l.failed("10.0.0.1", "ann@example.com").await;
    }
    let first = l.locked(&email_name(SIGN_IN, "ann@example.com")).await;
    l.failed("10.0.0.2", "ann@example.com").await;
    let second = l.locked(&email_name(SIGN_IN, "ann@example.com")).await;
    assert!((59..=60).contains(&first), "{first}");
    assert!((119..=120).contains(&second), "{second}");
}

#[tokio::test]
async fn a_successful_sign_in_clears_the_email() {
    let l = limiter(1000);
    for _ in 0..=PER_EMAIL.free {
        l.failed("10.0.0.1", "ann@example.com").await;
    }
    assert!(l.check("10.0.5.5", "ann@example.com").await.is_err());
    l.succeeded("ann@example.com").await;
    assert!(l.check("10.0.5.5", "ann@example.com").await.is_ok());
}

/// Issue #628. Closest test: `a_successful_sign_in_clears_the_email`, which counts one key per email in the sign-in scope;
/// this one needs a person key and an address key in another scope, and the address must keep its count.
#[tokio::test]
async fn a_success_clears_only_the_person_and_the_address_keeps_its_count() {
    let l = limiter(1000);
    for _ in 0..=PER_IP.free {
        l.failed_in("pending", "10.0.0.1", "u1").await;
    }
    assert!(l.check_person("pending", "u1").await.is_err());
    l.succeeded_in("pending", "u1").await;
    assert!(l.check_person("pending", "u1").await.is_ok());
    assert!(l.check_in("pending", "10.0.0.1", "10.0.0.1").await.is_err());
    assert!(l.check_in("pending", "10.0.0.2", "10.0.0.2").await.is_ok());
    // Issue #729: the self-test forgets the address's count after a deliberate wrong try, in that scope only.
    for _ in 0..=PER_IP.free {
        l.failed_address(SIGN_IN, "10.0.0.1", PER_IP).await;
    }
    l.self_test_forget_address("pending", "10.0.0.1").await;
    assert!(l.check_in("pending", "10.0.0.1", "10.0.0.1").await.is_ok());
    assert!(
        l.check_address(SIGN_IN, "10.0.0.1").await.is_err(),
        "another scope keeps its lock"
    );
}

/// Issue #852. Closest test: `a_success_clears_only_the_person_and_the_address_keeps_its_count`, where these checks were added
/// first (#733); the hook gets a test of its own so its name says what it shows. The other scope is locked on both keys, so a
/// lift that touched the person of another scope fails too.
#[tokio::test]
async fn the_self_test_lift_frees_both_keys_of_its_scope_and_no_key_of_another() {
    let l = limiter(1000);
    for _ in 0..=PER_IP.free {
        l.failed_in(SIGN_IN, "10.0.0.1", "u1").await;
        l.failed_in("pending", "10.0.0.1", "u1").await;
    }
    l.self_test_lift("pending", "10.0.0.1", "u1").await;
    assert!(l.check_address("pending", "10.0.0.1").await.is_ok());
    assert!(l.check_person("pending", "u1").await.is_ok());
    assert!(
        l.check_address(SIGN_IN, "10.0.0.1").await.is_err(),
        "the address keeps its lock in another scope"
    );
    assert!(
        l.check_person(SIGN_IN, "u1").await.is_err(),
        "the person keeps its lock in another scope"
    );
    for _ in 0..PER_EMAIL.free {
        l.failed_in("pending", "10.0.0.1", "u1").await;
    }
    assert!(
        l.check_in("pending", "10.0.0.1", "u1").await.is_ok(),
        "both counts started again"
    );
}

#[tokio::test]
async fn an_address_is_locked_after_its_own_free_failures() {
    let l = limiter(1000);
    for i in 0..=PER_IP.free {
        l.failed("10.9.9.9", &format!("user{i}@example.com")).await;
    }
    assert!(l.check("10.9.9.9", "new@example.com").await.is_err());
    assert!(l.check("10.9.9.8", "new@example.com").await.is_ok());
}

#[tokio::test]
async fn an_address_that_floods_is_refused_at_once() {
    let l = limiter(3);
    for _ in 0..3 {
        assert!(l.check("10.1.1.1", "a@example.com").await.is_ok());
    }
    let refused = l.check("10.1.1.1", "a@example.com").await;
    assert!(matches!(refused, Err(ApiError::TooManyAttempts(s)) if s >= 1));
    assert!(l.check("10.1.1.2", "a@example.com").await.is_ok());
}

#[tokio::test]
async fn counters_never_hold_an_email_in_clear() {
    assert!(!email_name(SIGN_IN, "ann@example.com").contains("ann"));
    assert_eq!(
        email_name(SIGN_IN, "A@x.com "),
        email_name(SIGN_IN, "a@x.com")
    );
    // A taken attempt shows its digest and only the name of the stores it holds, never their counters.
    let taken = limiter(60)
        .take(&Counter::person(SIGN_IN, "ann@example.com"))
        .await;
    let shown = format!("{taken:?}");
    assert!(shown.contains("Some(Stores)"), "{shown}");
    assert!(!shown.contains("ann"), "{shown}");
}

/// Issue #631. Closest test: `a_success_clears_only_the_person_and_the_address_keeps_its_count`, which calls `failed_in` and
/// `succeeded_in` by hand; this one goes through `attempt`, which must decide itself when to count, clear or do neither.
#[tokio::test]
async fn attempt_counts_wrong_answers_clears_the_person_on_a_right_one_and_ignores_faults() {
    let l = limiter(1000);
    let wrong =
        || async { ApiResult::<Verdict>::Ok(Verdict::Wrong(ApiError::field("code", "wrong"))) };
    let right = || async { Ok(Verdict::Right(())) };
    let ip = "10.0.0.1";
    let mut failures = 0;
    for round in 0..3 {
        // The right answer takes the person's last free attempt (issue #749).
        for _ in 0..PER_EMAIL.free - 1 {
            let r = l.attempt("2fa", ip, "u1", wrong()).await;
            assert!(
                matches!(r, Err(ApiError::Invalid(_))),
                "round {round}: {r:?}"
            );
            failures += 1;
        }
        assert!(
            l.attempt("2fa", ip, "u1", right()).await.is_ok(),
            "round {round}"
        );
    }
    // The person was cleared each time; the address still holds all its failures.
    assert!(l.check_person("2fa", "u1").await.is_ok());
    while failures < PER_IP.free {
        assert!(l.attempt("2fa", ip, "u2", wrong()).await.is_err());
        failures += 1;
        l.succeeded_in("2fa", "u2").await;
    }
    let locked = l.attempt("2fa", ip, "u1", right()).await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "{locked:?}"
    );
    // A locked attempt never runs its proof.
    let ran = std::sync::atomic::AtomicBool::new(false);
    let proof = async {
        ran.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(Verdict::Right(()))
    };
    assert!(l.attempt("2fa", ip, "u1", proof).await.is_err());
    assert!(!ran.load(std::sync::atomic::Ordering::SeqCst));
    // A fault counts nothing and clears nothing.
    let other = "10.0.0.2";
    // One less than the free number, so the faults below take the last free attempt (issue #749).
    for _ in 0..PER_EMAIL.free - 1 {
        assert!(l.attempt("2fa", other, "u3", wrong()).await.is_err());
    }
    for _ in 0..3 {
        let fault = async { ApiResult::<Verdict>::Err(ApiError::Internal("database down".into())) };
        assert!(matches!(
            l.attempt("2fa", other, "u3", fault).await,
            Err(ApiError::Internal(_))
        ));
    }
    assert!(
        l.check_in("2fa", other, "u3").await.is_ok(),
        "faults did not count"
    );
    assert!(l.attempt("2fa", other, "u3", wrong()).await.is_err());
    let after = l.attempt("2fa", other, "u3", right()).await;
    assert!(
        matches!(after, Err(ApiError::TooManyAttempts(_))),
        "a fault cleared nothing: {after:?}"
    );
}
