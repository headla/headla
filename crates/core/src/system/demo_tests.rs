//! Tests of the demo passwords: random, different per install and per account, policy-proof, and
//! never fixed (issue #102; ASVS V6.3.2, ETSI EN 303 645 provision 5.1, CWE-1392).

use super::*;

use std::cell::Cell;

/// Random demo passwords from at most 1,000 draws per account. `DemoPasswords::random()` draws
/// until the policy accepts one, so a policy that refuses every password (a broken
/// common-password check) would hang the test binary; this stops and fails the test instead,
/// and leaves no thread running (issue #1021).
fn random() -> DemoPasswords {
    DemoPasswords::drawn(1000)
        .unwrap_or_else(|| panic!("no random demo password passed the policy in 1,000 draws"))
}

// Closest test: `every_random_demo_password_passes_the_password_policy`, which runs the real
// policy, which accepts nearly every draw. Only a policy that refuses everything shows the stop.
#[test]
fn drawing_stops_after_its_draws_when_the_policy_refuses_every_password() {
    let tries = Cell::new(0);
    let refuse_all = |_: &str| {
        tries.set(tries.get() + 1);
        false
    };
    assert_eq!(first_fit(5, refuse_all), None);
    assert_eq!(tries.get(), 5, "exactly the given number of draws");
    let first = first_fit(5, |_| true).unwrap_or_default();
    assert_eq!(
        first.chars().count(),
        23,
        "the first draw is taken: {first}"
    );
    assert_eq!(DemoPasswords::drawn(0), None, "no draws, no passwords");
}

#[test]
fn two_installs_get_different_passwords_and_so_do_two_accounts() {
    let (a, b) = (random(), random());
    assert_ne!(a, b, "two installs must not share a demo password");
    assert!(a.0.iter().all(|p| !b.0.contains(p)));
    assert_ne!(a.0[0], a.0[1]);
    assert_ne!(a.0[1], a.0[2]);
    assert_ne!(a.0[0], a.0[2]);
}

#[test]
fn every_random_demo_password_passes_the_password_policy() {
    for _ in 0..200 {
        let p = random();
        for (account, password) in ACCOUNTS.iter().zip(&p.0) {
            assert_eq!(problem(account, password), None, "{password}");
            assert!(password.chars().count() >= 15, "{password}");
        }
    }
}

#[test]
fn a_random_password_uses_the_whole_alphabet_over_many_draws() {
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..100 {
        seen.extend(random_text().chars().filter(|c| *c != '-'));
    }
    assert!(seen.len() >= 30, "only {} different characters", seen.len());
}

#[test]
fn an_override_is_checked_by_the_same_policy() {
    for weak in [
        "short",
        "qwerty",
        "password12345678",
        "aaaaaaaaaaaaaaaaaaaa",
    ] {
        let why = DemoPasswords::same(weak).err().unwrap_or_default();
        assert!(
            why.starts_with("HEADLA_DEMO_PASSWORD is refused"),
            "{weak}: {why}"
        );
    }
    let ok = DemoPasswords::same("a long sentence nobody guesses 7391").unwrap();
    assert!(ok
        .0
        .iter()
        .all(|p| p == "a long sentence nobody guesses 7391"));
}

#[test]
fn a_password_made_of_the_account_name_is_refused() {
    assert!(DemoPasswords::same("admin@example.com-1234").is_err());
}

#[test]
fn the_logins_name_each_account_once_and_never_show_in_debug_output() {
    let p = random();
    let logins = p.logins();
    assert_eq!(logins.len(), 3);
    assert_eq!(logins[0].1, "admin@example.com");
    assert_eq!(p.of("editor@example.com"), Some(p.0[1].as_str()));
    assert_eq!(p.of("nobody@example.com"), None);
    let shown = format!("{p:?}");
    assert!(p.0.iter().all(|x| !shown.contains(x.as_str())), "{shown}");
}
