//! Removing a way to sign in tells the person by email, with the change (issue #531 moved the notice into
//! `attach_method_notice`): the message is stored with the unlink, and an unlink that finds nothing sends none.
//!
//! Closest existing test: `an_account_that_is_not_active_is_locked_but_gets_no_message` in `lock_mail_tests.rs`, which
//! also reads the queued messages; it is about account locks and does not link a provider, so it cannot be extended.
//! No other test of this crate unlinks a provider.

use super::Fresh;
use crate::auth::security_tests::{with_ann, PASSWORD};
use crate::auth::Origin;
use headla_core::{ApiError, Audit, Caller};
use headla_db::Purpose;

#[tokio::test]
async fn unlinking_a_provider_sends_the_sign_in_method_message() {
    let (s, f) = with_ann().await;
    let ann = Caller {
        user: Some("u1".into()),
        ..Caller::anon()
    };
    let link = Audit::new(&ann, "identity_linked", "users", "u1");
    let identities = &s.auth.providers.identities;
    let linked = identities
        .add(("u1", "github", "sub-1"), "ann@example.com", link)
        .await;
    assert_eq!(linked, Ok(()));
    let proof = Fresh {
        password: PASSWORD.into(),
        ..Fresh::default()
    };
    let missing = s.auth.unlink(&ann, 99, &proof, Origin::default()).await;
    assert!(missing.is_err(), "no such sign-in method");
    assert_eq!(
        f.outbox.queued(),
        [],
        "nothing was removed, nothing is sent"
    );
    let from = Origin {
        ip: Some("5.5.5.5".into()),
        request: Some("req-u".into()),
        user_agent: Some("Agent/2.0".into()),
    };
    f.users.choose_zone("u1", "Asia/Yangon");
    let removed = s.auth.unlink(&ann, 1, &proof, from.clone()).await;
    assert_eq!(removed, Ok(()));
    assert_eq!(
        f.outbox.queued(),
        [(
            "ann@example.com".to_string(),
            "sign_in_method_changed".to_string()
        )]
    );
    crate::testing::assert_says_when_in_yangon(&f, "sign_in_method_changed");
    let log = f.log.lock().map(|l| l.clone()).unwrap_or_default();
    let unlinked = log.iter().find(|a| a.action == "identity_unlinked");
    let unlinked = unlinked.map(|a| (&a.ip, &a.agent, &a.request));
    assert_eq!(
        unlinked,
        Some((&from.ip, &from.user_agent, &from.request)),
        "the activity record names where the unlink came from"
    );
}

// Issue #1163. Closest test: the one above, which proves who the person is with their password; an account that adds one has none.
#[tokio::test]
async fn adding_a_password_saves_it_and_sends_the_message() {
    let (s, f) = with_ann().await;
    if let Ok(mut users) = f.users.users.lock() {
        users[0].password_hash.clear();
    }
    let hash = || async {
        let ann = s.users.find("u1").await;
        ann.map(|p| p.user.password_hash).unwrap_or_default()
    };
    let ann = Caller {
        user: Some("u1".into()),
        ..Caller::anon()
    };
    let ticket = s.auth.one_time.ticket("u1", Purpose::Fresh, "github").await;
    let ticket = ticket.expect("a ticket");
    let refused = s.auth.add_password(&ann, "no ticket", PASSWORD).await;
    assert!(
        matches!(refused, Err(ApiError::ForbiddenBecause(_))),
        "{refused:?}"
    );
    assert_eq!(hash().await, "");
    assert_eq!(s.auth.add_password(&ann, &ticket, PASSWORD).await, Ok(()));
    let works = crate::auth::verify_password(PASSWORD, &hash().await).await;
    assert_eq!(works, Ok(true));
    let mail = ("ann@example.com".into(), "password_changed".into());
    assert_eq!(f.outbox.queued(), [mail]);
    let again = s.auth.add_password(&ann, &ticket, PASSWORD).await;
    assert!(matches!(again, Err(ApiError::Conflict(_))), "{again:?}");
}

// Closest test: the first one (it sets up the linked provider); `actor` needs no setup, so a plain unit test.
#[test]
fn the_provider_actor_carries_address_agent_and_request() {
    let from = Origin {
        ip: Some("1.2.3.4".into()),
        request: Some("req-a".into()),
        user_agent: Some("Agent/3.0".into()),
    };
    let who = super::engine::actor(Some("u9"), &from);
    assert_eq!(who.user.as_deref(), Some("u9"));
    assert_eq!(who.ip, from.ip);
    assert_eq!(who.agent, from.user_agent);
    assert_eq!(who.request, from.request);
}
