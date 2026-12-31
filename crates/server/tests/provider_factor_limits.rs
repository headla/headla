//! The limits on the code of a provider sign-in that waits for its second factor (issue #628; ASVS 5.0.0 V6.3.1): a wrong code
//! counts for the person and for the address, an unknown ticket for the address only, and a right code clears only the person's
//! count. The address lock is checked before the ticket is looked up, the person's lock before the code is checked.
//!
//! Closest tests: `a_provider_sign_in_still_asks_for_the_second_factor` and
//! `a_locked_account_cannot_finish_a_provider_sign_in_with_its_code` in `provider_factors.rs`. They send from no address and one
//! person; these tests need several addresses (an edge with its general limit off) and a second person, and that file has no room.

mod common;

use common::edge::on_redis;
use common::providers::{link, rig, rig_on, sign_in, ticket, waiting, Rig};
use common::{next_code, send_via, turn_on, Answer, Via};
use headla_api::Edge;
use headla_core::{ApiLimits, TrustedProxies, PER_EMAIL, PER_IP};
use headla_testkit::wait::together;
use headla_testkit::{with_env, AUTHOR_PW};
use serde_json::json;
use std::sync::Arc;

const A: &str = "198.51.100.1:4000";
const B: &str = "198.51.100.2:4000";
const C: &str = "198.51.100.3:4000";
const D: &str = "198.51.100.4:4000";

/// `POST /auth/pending` from the address `peer`, with no general rate limit in the way.
async fn code_from(rig: &Rig, peer: &'static str, ticket: &str, otp: &str) -> Answer {
    let off = ApiLimits {
        reads_per_minute: 0,
        writes_per_minute: 0,
        ..ApiLimits::default()
    };
    let via = Via {
        edge: Some(Edge::new(&rig.s, TrustedProxies::default(), off)),
        peer: Some(peer),
    };
    let body = json!({"ticket": ticket, "otp": otp});
    send_via(&rig.s, &via, ("POST", "/auth/pending"), (None, body), &[]).await
}

/// A new waiting sign-in of the person the provider signs in now.
async fn again(rig: &Rig) -> String {
    ticket(&sign_in(rig, "google").await, "pending")
}

#[tokio::test]
async fn a_right_code_clears_the_wrong_codes_before_it() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (secret, mut waits) = waiting(&rig).await;
        for round in 0..2 {
            if round > 0 {
                waits = again(&rig).await;
            }
            // The right code takes the last free attempt (issue #749).
            for i in 0..PER_EMAIL.free - 1 {
                let wrong = code_from(&rig, A, &waits, "000000").await;
                assert_eq!(wrong.status, 401, "round {round}, try {i}: {}", wrong.body);
            }
            let right = code_from(&rig, A, &waits, &next_code(&env, &secret).await).await;
            assert_eq!(right.status, 200, "round {round}: {}", right.body);
        }
    })
    .await;
}

#[tokio::test]
async fn wrong_codes_follow_the_person_and_unknown_tickets_stay_with_the_address() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (secret, waits) = waiting(&rig).await;
        for i in 0..PER_EMAIL.free {
            let unknown = code_from(&rig, C, &format!("made-up-{i}"), "000000").await;
            assert_eq!(unknown.status, 401, "unknown ticket {i}: {}", unknown.body);
        }
        let locked = code_from(&rig, C, "made-up-last", "000000").await;
        assert_eq!(locked.status, 429, "{}", locked.body);
        let real = code_from(&rig, C, &waits, "000000").await;
        assert_eq!(
            real.status, 429,
            "the address is refused before the look-up"
        );
        let other = code_from(&rig, B, &waits, "000000").await;
        assert_eq!(
            other.status, 401,
            "unknown tickets never count for the person"
        );
        // The code from B above was the person's first wrong one; these use the rest of the free number (issue #749).
        for i in 0..PER_EMAIL.free - 1 {
            let wrong = code_from(&rig, A, &waits, "000000").await;
            assert_eq!(wrong.status, 401, "wrong code {i}: {}", wrong.body);
        }
        let right = code_from(&rig, D, &waits, &next_code(&env, &secret).await).await;
        assert_eq!(
            right.status, 429,
            "the person's lock follows them: {}",
            right.body
        );
    })
    .await;
}

#[tokio::test]
async fn wrong_codes_count_for_the_address_across_sign_ins() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (secret, mut waits) = waiting(&rig).await;
        let mut failures = 0;
        while failures < PER_IP.free {
            for _ in 0..(PER_EMAIL.free - 1).min(PER_IP.free - failures) {
                let wrong = code_from(&rig, A, &waits, "000000").await;
                assert_eq!(wrong.status, 401, "failure {failures}: {}", wrong.body);
                failures += 1;
            }
            if failures < PER_IP.free {
                let right = code_from(&rig, A, &waits, &next_code(&env, &secret).await).await;
                assert_eq!(right.status, 200, "after {failures}: {}", right.body);
                waits = again(&rig).await;
            }
        }
        let code = next_code(&env, &secret).await;
        let locked = code_from(&rig, A, &waits, &code).await;
        assert_eq!(locked.status, 429, "the address is locked: {}", locked.body);
        let elsewhere = code_from(&rig, B, &again(&rig).await, &code).await;
        assert_eq!(elsewhere.status, 200, "{}", elsewhere.body);
    })
    .await;
}

/// Issue #749. Closest test: `a_right_code_clears_the_wrong_codes_before_it` above, which sends its codes one after another on
/// memory only; a burst must meet the person's count while the first codes are still being checked, on both stores. Each code
/// comes from its own address, so only the person's count can stop them.
#[tokio::test]
async fn twenty_wrong_codes_at_once_get_no_more_answers_than_codes_one_by_one() {
    let peers: Vec<&'static str> = (0..20)
        .map(|i| &*Box::leak(format!("198.51.100.{}:4000", 10 + i).into_boxed_str()))
        .collect();
    for store in ["redis", "memory"] {
        let peers = peers.clone();
        with_env(true, |env| async move {
            let s = match store {
                "redis" => on_redis(&env).await,
                _ => Arc::new(env.offline_services()),
            };
            let rig = rig_on(s).await;
            let (secret, waits) = waiting(&rig).await;
            let all = peers
                .iter()
                .copied()
                .map(|peer| code_from(&rig, peer, &waits, "000000"));
            let answers = together(all).await;
            let checked: Vec<u16> = answers
                .iter()
                .map(|a| a.status)
                .filter(|c| *c != 429)
                .collect();
            // The issue's bound: at most the free codes are checked; the one that would go over them is refused.
            assert_eq!(checked, vec![401; PER_EMAIL.free as usize], "{store}");
            let right = code_from(&rig, D, &waits, &next_code(&env, &secret).await).await;
            assert_eq!(
                right.status, 429,
                "{store}: the person is locked: {}",
                right.body
            );
        })
        .await;
    }
}

#[tokio::test]
async fn the_right_code_of_another_person_does_not_clear_a_waiting_sign_in() {
    with_env(true, |env| async move {
        let rig = rig(&env).await;
        let (_, victim) = waiting(&rig).await;
        // Every one of these is refused as a wrong code (401), not as a lock, so the 429 below comes from the person's lock.
        for i in 0..PER_EMAIL.free {
            let wrong = code_from(&rig, A, &victim, "000000").await;
            assert_eq!(wrong.status, 401, "wrong code {i}: {}", wrong.body);
        }
        let locked = code_from(&rig, A, &victim, "000000").await;
        assert_eq!(locked.status, 429, "{}", locked.body);
        let mut own = link(&rig, "google", "g-9", ("author@example.com", AUTHOR_PW)).await;
        let (secret, _) = turn_on(&rig.s, &mut own).await;
        let mine = again(&rig).await;
        let right = code_from(&rig, A, &mine, &next_code(&env, &secret).await).await;
        assert_eq!(
            right.status, 200,
            "not locked by another's mistakes: {}",
            right.body
        );
        let still = code_from(&rig, A, &victim, "000000").await;
        assert_eq!(still.status, 429, "{}", still.body);
    })
    .await;
}
