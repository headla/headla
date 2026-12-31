//! The linking rules: who a provider sign-in becomes, who may sign up, what may not be removed.

use super::*;

fn claim(email: Option<&str>, verified: bool) -> Claim<'_> {
    Claim {
        email,
        email_verified: verified,
    }
}

#[test]
fn a_person_already_linked_signs_in_whatever_the_address_says() {
    let other = ByEmail {
        id: "b",
        verified: true,
        administrator: false,
    };
    assert_eq!(
        resolve(Some("a"), Some(other), claim(Some("x@y.z"), true)),
        Outcome::SignIn("a")
    );
    assert_eq!(
        resolve(Some("a"), None, claim(None, false)),
        Outcome::SignIn("a")
    );
}

#[test]
fn an_address_that_matches_links_only_when_both_sides_are_verified() {
    let verified = ByEmail {
        id: "b",
        verified: true,
        administrator: false,
    };
    let unverified = ByEmail {
        id: "b",
        verified: false,
        administrator: false,
    };
    let said = claim(Some("x@y.z"), true);
    assert_eq!(
        resolve(None, Some(verified), said),
        Outcome::LinkAndSignIn("b")
    );
    assert_eq!(
        resolve(None, Some(unverified), said),
        Outcome::LinkFromAccount
    );
    assert_eq!(
        resolve(None, Some(verified), claim(Some("x@y.z"), false)),
        Outcome::LinkFromAccount,
        "a provider that does not say the address is verified never takes an account"
    );
    // The account of an administrator is linked from their profile only (issue #1850); once it is, the person signs in.
    let administrator = ByEmail {
        administrator: true,
        ..verified
    };
    assert_eq!(
        resolve(None, Some(administrator), said),
        Outcome::LinkFromAccount
    );
    assert_eq!(
        resolve(Some("b"), Some(administrator), said),
        Outcome::SignIn("b")
    );
}

#[test]
fn a_stranger_signs_up_when_the_provider_gave_an_address() {
    assert_eq!(
        resolve(None, None, claim(Some("x@y.z"), true)),
        Outcome::SignUp
    );
    assert_eq!(
        resolve(None, None, claim(Some("  "), true)),
        Outcome::NoEmail
    );
    assert_eq!(resolve(None, None, claim(None, true)), Outcome::NoEmail);
}

#[test]
fn sign_up_needs_it_on_a_verified_address_and_an_allowed_domain() {
    let team = vec!["example.com".to_string(), "Corp.Test".to_string()];
    assert_eq!(
        may_sign_up(false, &[], ("a@example.com", true)),
        Err(SignUpRefusal::Closed)
    );
    assert_eq!(
        may_sign_up(true, &[], ("a@example.com", false)),
        Err(SignUpRefusal::Unverified)
    );
    assert_eq!(may_sign_up(true, &[], ("a@anywhere.org", true)), Ok(()));
    assert_eq!(may_sign_up(true, &team, ("a@EXAMPLE.com", true)), Ok(()));
    assert_eq!(may_sign_up(true, &team, ("a@corp.test", true)), Ok(()));
    assert_eq!(
        may_sign_up(true, &team, ("a@evil.example.com", true)),
        Err(SignUpRefusal::Domain)
    );
    assert_eq!(
        may_sign_up(true, &team, ("a@example.com.evil.org", true)),
        Err(SignUpRefusal::Domain)
    );
    assert_eq!(
        may_sign_up(true, &team, ("no-at-sign", true)),
        Err(SignUpRefusal::Domain)
    );
}

#[test]
fn the_domain_is_what_follows_the_last_at_sign() {
    assert_eq!(domain_of(" A@Example.COM "), "example.com");
    assert_eq!(domain_of("\"a@b\"@example.com"), "example.com");
    assert_eq!(domain_of("none"), "");
}

#[test]
fn the_last_way_to_sign_in_is_never_removed() {
    assert!(may_remove(true, 1));
    assert!(may_remove(true, 0));
    assert!(may_remove(false, 2));
    assert!(!may_remove(false, 1));
    assert!(!may_remove(false, 0));
}

#[test]
fn the_providers_own_second_factor_counts_only_when_trusted_and_claimed() {
    let mfa = vec!["pwd".to_string(), "mfa".to_string()];
    let plain = vec!["pwd".to_string()];
    assert!(mfa_counts(true, &mfa));
    assert!(!mfa_counts(false, &mfa));
    assert!(!mfa_counts(true, &plain));
    assert!(!mfa_counts(true, &[]));
}
