//! One-time links with a fake repository: generation, expiry, single use, and
//! that only a digest is stored.

use super::*;
use crate::testing::FakeOneTime;

fn one_time() -> (OneTime, Arc<FakeOneTime>) {
    let fake = Arc::new(FakeOneTime::default());
    (OneTime::new(fake.clone()), fake)
}

#[tokio::test]
async fn a_secret_is_long_random_and_only_its_digest_is_stored() {
    let (links, fake) = one_time();
    let a = links.issue("u1", Purpose::Reset).await.unwrap_or_default();
    let b = links.issue("u2", Purpose::Reset).await.unwrap_or_default();
    assert!(
        a.len() >= 64 && a.chars().all(|c| c.is_ascii_hexdigit()),
        "{a}"
    );
    assert_ne!(a, b);
    let stored = fake.hashes();
    assert!(!stored.iter().any(|h| *h == a || h.contains(&a)));
    assert!(stored.contains(&token_digest(&a)));
}

#[tokio::test]
async fn a_link_works_once_for_the_right_person_and_purpose() {
    let (links, _fake) = one_time();
    let secret = links.issue("u1", Purpose::Invite).await.unwrap_or_default();
    let first = links.consume(&secret).await.unwrap_or(None);
    assert_eq!(first, Some(("u1".to_string(), Purpose::Invite)));
    assert_eq!(
        links.consume(&secret).await.unwrap_or(None),
        None,
        "single use"
    );
    assert_eq!(links.consume("not a secret").await.unwrap_or(None), None);
    assert_eq!(links.consume("").await.unwrap_or(None), None);
}

#[tokio::test]
async fn an_expired_link_no_longer_works() {
    let (links, fake) = one_time();
    let secret = links.issue("u1", Purpose::Reset).await.unwrap_or_default();
    fake.expire_all();
    assert_eq!(links.consume(&secret).await.unwrap_or(None), None);
}

#[tokio::test]
async fn a_newer_link_replaces_the_older_one_of_the_same_purpose_only() {
    let (links, _fake) = one_time();
    let old_reset = links.issue("u1", Purpose::Reset).await.unwrap_or_default();
    let invite = links.issue("u1", Purpose::Invite).await.unwrap_or_default();
    let new_reset = links.issue("u1", Purpose::Reset).await.unwrap_or_default();
    assert_eq!(
        links.consume(&old_reset).await.unwrap_or(None),
        None,
        "replaced"
    );
    assert!(links.consume(&new_reset).await.unwrap_or(None).is_some());
    assert!(
        links.consume(&invite).await.unwrap_or(None).is_some(),
        "another purpose is untouched"
    );
}

#[test]
fn the_lifetimes_are_ten_minutes_for_a_reset_and_an_hour_for_an_invite() {
    // ASVS 5.0.0 V6.5.5: an out-of-band authentication request lives 10 minutes at most. An
    // invite is an activation code (V6.4.1), which only has to be short.
    assert_eq!(
        (minutes(Purpose::Reset), minutes(Purpose::Invite)),
        (10, 60)
    );
}
