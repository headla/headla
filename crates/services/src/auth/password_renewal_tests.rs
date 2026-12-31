//! A stored hash of a lower cost is renewed at the sign-in (issue #1506; OWASP ASVS 5.0.0 V11.2.2 and V11.4.2).
//!
//! The closest tests are `sign_in_refresh_and_tokens` in `auth_tests.rs`, which signs in with a hash of today's cost only, and
//! `a_password_whose_basis_changed_after_the_check_leaves_nothing_behind` in `password_link_tests.rs`, whose changes are all refused; neither
//! file looks at the hash after a sign-in.

use super::passwords::{is_outdated, MEMORY_KIB, PASSES};
use super::{hash_password, verify_password};
use crate::testing::{actions, assert_renewed, from, logs, services, signed_in, user, Fakes};
use crate::Services;
use argon2::{Algorithm, Argon2, Params, PasswordHasher, Version};
use headla_core::*;
use std::sync::atomic::Ordering::SeqCst;

const EMAIL: &str = "ann@example.com";
const PASSWORD: &str = "a long passphrase 8841";
const NEW: &str = "another long passphrase 7702";

/// A hash of [`PASSWORD`] made with this algorithm, version and cost (memory in KiB, passes).
fn made_with(algorithm: Algorithm, version: Version, (memory, passes): (u32, u32)) -> String {
    let params = Params::new(memory, passes, 1, None).expect("a cost");
    let hasher = Argon2::new(algorithm, version, params);
    let hash = hasher.hash_password(PASSWORD.as_bytes());
    hash.expect("a hash").to_string()
}

/// A hash of [`PASSWORD`] from a release that asked for less.
fn cheap() -> String {
    made_with(Algorithm::Argon2id, Version::V0x13, (7_168, 1))
}

/// Services with Ann, whose stored hash is `hash`.
fn with_ann(hash: &str) -> (Services, Fakes) {
    let (s, f) = services(Snapshot::default());
    let mut ann = user("u1", EMAIL);
    ann.password_hash = hash.into();
    f.users.add(ann, &[]);
    (s, f)
}

fn ann(f: &Fakes) -> User {
    f.users.users.lock().expect("the people")[0].clone()
}

/// Another request stores `hash` for Ann just before the next write that compares the hash.
fn meanwhile(f: &Fakes, hash: String) {
    let other = Box::new(move |u: &mut User| u.password_hash = hash);
    *f.users.meanwhile.lock().expect("the plan") = Some(other);
}

#[test]
fn a_hash_is_outdated_below_the_cost_of_today_or_with_another_algorithm() {
    use Algorithm::{Argon2d, Argon2i, Argon2id};
    let (now, today) = (Version::V0x13, (MEMORY_KIB, PASSES));
    for (algorithm, version, cost, outdated) in [
        (Argon2id, now, today, false),
        (Argon2id, now, (MEMORY_KIB + 1, PASSES), false),
        (Argon2id, now, (MEMORY_KIB, PASSES + 1), false),
        (Argon2id, now, (MEMORY_KIB - 1, PASSES), true),
        (Argon2id, now, (MEMORY_KIB, PASSES - 1), true),
        (Argon2id, Version::V0x10, today, true),
        (Argon2i, now, today, true),
        (Argon2d, now, today, true),
    ] {
        let hash = made_with(algorithm, version, cost);
        assert_eq!(is_outdated(&hash), outdated, "{hash}");
    }
    assert!(is_outdated("not a hash"));
}

#[tokio::test]
async fn a_sign_in_renews_a_cheaper_hash_and_nothing_else() {
    let argon2i = made_with(Algorithm::Argon2i, Version::V0x13, (MEMORY_KIB, PASSES));
    for old in [cheap(), argon2i] {
        let (s, f) = with_ann(&old);
        let first = s.auth.login(EMAIL, PASSWORD, from("1.2.3.4")).await;
        let first = first.expect("a session");
        let renewed = ann(&f);
        assert_ne!(renewed.password_hash, old);
        assert!(!is_outdated(&renewed.password_hash));
        let right = verify_password(PASSWORD, &renewed.password_hash).await;
        assert_eq!(right, Ok(true), "it is a hash of the same password");
        assert_eq!(renewed.token_version, 0, "no session ends");
        assert_eq!(actions(&f.log), ["login users u1"], "no other entry");
        let session = s.auth.authenticate(Some(&first.access_token), None).await;
        assert!(session.is_ok(), "{:?}", session.err());
        // The renewed hash has the cost of today, so the next sign-in leaves it alone.
        let next = s.auth.login(EMAIL, PASSWORD, from("1.2.3.4")).await;
        assert!(next.is_ok(), "{:?}", next.err());
        assert_eq!(ann(&f).password_hash, renewed.password_hash);
    }
}

#[tokio::test]
async fn a_sign_in_that_does_not_succeed_renews_nothing() {
    let old = cheap();
    let (s, f) = with_ann(&old);
    let wrong = s.auth.login(EMAIL, "not it", from("1.2.3.4")).await;
    assert_eq!(wrong.err(), Some(ApiError::InvalidCredentials));
    assert_eq!(ann(&f).password_hash, old, "a wrong password");
    f.users.change("u1", |u| u.totp_enabled = true);
    let no_code = s.auth.login(EMAIL, PASSWORD, from("1.2.3.4")).await;
    assert_eq!(no_code.err(), Some(ApiError::OtpRequired));
    assert_eq!(ann(&f).password_hash, old, "no code yet");
}

#[tokio::test]
async fn a_password_changed_between_the_check_and_the_renewal_is_kept() {
    let (s, f) = with_ann(&cheap());
    let changed = hash_password(NEW).await.expect("a hash");
    meanwhile(&f, changed.clone());
    let answer = s.auth.login(EMAIL, PASSWORD, from("1.2.3.4")).await;
    assert!(answer.is_ok(), "{:?}", answer.err());
    assert_eq!(ann(&f).password_hash, changed);
}

#[tokio::test]
async fn a_renewal_that_fails_is_logged_and_the_sign_in_goes_on() {
    let old = cheap();
    let (s, f) = with_ann(&old);
    f.users.fail_update.store(true, SeqCst);
    let (logged, guard) = logs::capture_lines();
    let answer = s.auth.login(EMAIL, PASSWORD, from("1.2.3.4")).await;
    drop(guard);
    assert!(answer.is_ok(), "{:?}", answer.err());
    assert_eq!(ann(&f).password_hash, old);
    let lines = logs::names(&logged).join("\n");
    assert!(
        lines.contains("could not renew the password hash"),
        "{lines}"
    );
    assert!(
        !lines.contains(PASSWORD) && !lines.contains("$argon2"),
        "{lines}"
    );
}

/// The other order of the two writes: the renewal comes between the check of the current password and the save of the new one.
#[tokio::test]
async fn a_renewal_beside_a_password_change_does_not_refuse_the_change() {
    let (s, f) = with_ann(&hash_password(PASSWORD).await.expect("a hash"));
    let me = signed_in(&s, EMAIL, PASSWORD, from("1.2.3.4")).await;
    meanwhile(&f, hash_password(PASSWORD).await.expect("a hash"));
    let changed = s.auth.change_password(&me, PASSWORD, NEW).await;
    assert_renewed(&changed);
    let stored = ann(&f).password_hash;
    assert_eq!(verify_password(NEW, &stored).await, Ok(true));
}
