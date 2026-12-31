//! Which account a provider's person is and what linking a provider does, with fake repositories: each reads the whole account through
//! `account_of` (issue #1142).
//!
//! Closest existing test: `unlinking_a_provider_sends_the_sign_in_method_message` in `method_notice_tests.rs`, which adds the identity
//! straight to the repository and never reads an account through a provider. The flows through the router are in `crates/server/tests`,
//! which the merge gate does not run for a change in this crate.

use super::oidc::Verified;
use super::support_tests::config;
use super::Finished;
use crate::auth::network_tests;
use crate::auth::security_tests::with_ann;
use crate::auth::Origin;
use crate::testing::{actions, user};
use headla_core::{ApiError, Caller};

/// What a provider says of the person `subject` with Ann's address.
fn verified(subject: &str) -> Verified {
    Verified {
        issuer: "https://idp.example.com".into(),
        subject: subject.into(),
        email: Some("ann@example.com".into()),
        email_verified: true,
        name: None,
        amr: vec![],
    }
}

#[tokio::test]
async fn a_linked_provider_leads_to_the_account_and_is_listed_there() {
    let (s, f) = with_ann().await;
    f.users.add(user("u2", "bo@example.com"), &[]);
    let v = verified("person-1");
    let link = async |who: Option<&'static str>| {
        let from = Origin::default();
        s.auth.provider_link("oidc", who, (&v, "key-1"), from).await
    };
    assert!(matches!(link(None).await, Err(ApiError::Forbidden)));
    assert!(matches!(link(Some("gone")).await, Err(ApiError::Forbidden)));
    for again in [false, true] {
        let done = link(Some("u1")).await;
        assert!(
            matches!(done, Ok(Finished::Linked(id)) if id == "oidc"),
            "again: {again}"
        );
    }
    assert!(
        matches!(link(Some("u2")).await, Err(ApiError::Conflict(_))),
        "it is Ann's"
    );
    let of = async |id: &str| {
        let who = Caller {
            user: Some(id.into()),
            ..Caller::anon()
        };
        let m = s.auth.sign_in_methods(&who).await.unwrap();
        (m.has_password, m.providers.len())
    };
    assert_eq!((of("u1").await, of("u2").await), ((true, 1), (false, 0)));
    // The provider's person signs in to the account they are linked to.
    let from = Origin::default();
    let account = s.auth.account_for(&config(), (&v, "key-1"), &from).await;
    let account = account.map(|(u, link)| (u.id, link));
    assert_eq!(account, Ok(("u1".to_string(), false)));
}

#[tokio::test]
async fn a_verified_address_leads_to_its_account_and_an_unproven_one_does_not() {
    let (s, f) = with_ann().await;
    let (v, from) = (verified("person-2"), Origin::default());
    let account = async || s.auth.account_for(&config(), (&v, "key-2"), &from).await;
    let refused = account().await.map(|(u, link)| (u.id, link));
    assert!(
        matches!(refused, Err(ApiError::ForbiddenBecause(_))),
        "{refused:?}"
    );
    if let Some(ann) = f.users.users.lock().unwrap().first_mut() {
        ann.email_verified = true;
    }
    let found = account().await.map(|(u, link)| (u.id, link));
    assert_eq!(found, Ok(("u1".to_string(), true)));
    // Finding the account writes nothing; the sign-in links it at its end (issue #1326).
    let owner = || s.auth.providers.identities.owner("oidc", "key-2");
    assert_eq!(owner().await, Ok(None));
    let method = s.auth.method("oidc").unwrap();
    let (cfg, person) = (config(), (v.clone(), "key-2".to_string()));
    let done = s.auth.provider_sign_in(method, &cfg, person, false, from);
    assert!(matches!(done.await, Ok(Finished::Tokens(_))));
    let linked = owner().await;
    assert_eq!(linked, Ok(Some("u1".to_string())), "linked on the way");
}

/// Issue #1850. Closest test: `a_verified_address_leads_to_its_account_and_an_unproven_one_does_not` above, whose Ann holds no role.
#[tokio::test]
async fn a_verified_address_never_leads_to_an_administrator_and_a_link_from_the_profile_does() {
    let (s, f) = network_tests::with_ann("root").await;
    f.users.users.lock().unwrap()[0].email_verified = true;
    let from = crate::testing::from(network_tests::INSIDE);
    let method = s.auth.method("oidc").unwrap();
    let cfg = config();
    let sign_in = async || {
        let person = (verified("person-3"), "key-3".to_string());
        s.auth
            .provider_sign_in(method, &cfg, person, false, from.clone())
            .await
    };
    let refused = sign_in().await;
    assert!(
        matches!(&refused, Err(ApiError::ForbiddenBecause(why)) if why.contains("link this provider from your profile")),
        "{refused:?}"
    );
    let owner = || s.auth.providers.identities.owner("oidc", "key-3");
    assert_eq!(owner().await, Ok(None));
    assert_eq!(actions(&f.log), Vec::<String>::new());
    let v = verified("person-3");
    let linked = s
        .auth
        .provider_link("oidc", Some("u1"), (&v, "key-3"), from.clone());
    assert!(matches!(linked.await, Ok(Finished::Linked(_))));
    assert!(matches!(sign_in().await, Ok(Finished::Tokens(_))));
}
