//! Changing the email address with fake repositories: the password is asked for again, the
//! new address stays pending until its link is used, the old address is told, and every step
//! is in the activity list (OWASP Authentication Cheat Sheet, "Changing A User's Registered
//! Email Address"; ASVS 5.0.0 V7.5.1, V6.3.7).

use crate::auth::reauth::Proof;
use crate::auth::{hash_password, Origin};
use crate::testing::{services, user, Fakes};
use crate::Services;
use headla_core::*;

const PASSWORD: &str = "a long passphrase of words";

async fn with_ann() -> (Services, Fakes, Caller) {
    let (s, f) = services(Snapshot::default());
    let mut ann = user("u1", "ann@example.com");
    ann.password_hash = hash_password(PASSWORD).await.unwrap_or_default();
    f.users.add(ann, &[]);
    let acc = Caller {
        user: Some("u1".into()),
        session: Some("s1".into()),
        ip: Some("10.0.0.1".into()),
        request: Some("req-1".into()),
        ..Caller::anon()
    };
    (s, f, acc)
}

fn password(p: &str) -> Proof<'_> {
    Proof {
        password: p,
        code: "",
    }
}

fn from() -> Origin {
    Origin {
        ip: Some("203.0.113.5".into()),
        request: Some("req-2".into()),
        user_agent: None,
    }
}

fn secret_of(f: &Fakes) -> String {
    let link = f
        .outbox
        .last_link("email_change_confirm")
        .unwrap_or_default();
    link.rsplit("token=").next().unwrap_or("").to_string()
}

fn actions(f: &Fakes) -> Vec<String> {
    f.log
        .lock()
        .map(|l| l.iter().map(|a| a.action.clone()).collect())
        .unwrap_or_default()
}

#[tokio::test]
async fn a_wrong_password_changes_nothing_and_sends_nothing() {
    let (s, f, acc) = with_ann().await;
    let r = s
        .account
        .request_email_change(&acc, "new@example.com", password("wrong password 1"))
        .await;
    let fields = r.err().map(|e| e.field_errors()).unwrap_or_default();
    assert_eq!(fields.first().map(|e| e.field.as_str()), Some("password"));
    assert!(f.outbox.queued().is_empty());
    let none = s
        .account
        .request_email_change(&acc, "new@example.com", Proof::default())
        .await;
    assert!(none.is_err(), "no password at all");
    assert!(f.outbox.queued().is_empty());
}

#[tokio::test]
async fn a_request_leaves_the_address_alone_and_asks_the_new_one_and_tells_the_old_one() {
    let (s, f, acc) = with_ann().await;
    let shown = s
        .account
        .request_email_change(&acc, " New@Example.com ", password(PASSWORD))
        .await;
    assert_eq!(shown.as_deref(), Ok("new@example.com"));
    assert_eq!(
        f.outbox.queued(),
        vec![
            (
                "new@example.com".to_string(),
                "email_change_confirm".to_string()
            ),
            (
                "ann@example.com".to_string(),
                "email_change_notice".to_string()
            ),
        ]
    );
    let link = f
        .outbox
        .last_link("email_change_confirm")
        .unwrap_or_default();
    assert!(link.contains("/admin/confirm-email#token="), "{link}");
    // Nothing has changed yet, and the request is in the activity list.
    let now = s.users.find("u1").await.map(|u| u.user.email);
    assert_eq!(now.as_deref(), Ok("ann@example.com"));
    assert_eq!(actions(&f), ["email_change_requested"]);
}

#[tokio::test]
async fn the_link_applies_the_change_once_and_the_old_address_is_told() {
    let (s, f, acc) = with_ann().await;
    f.users.choose_zone("u1", "Asia/Yangon");
    let asked = s
        .account
        .request_email_change(&acc, "new@example.com", password(PASSWORD))
        .await;
    assert!(asked.is_ok());
    let secret = secret_of(&f);
    let applied = s.account.confirm_email_change(&secret, from()).await;
    assert_eq!(applied.as_deref(), Ok("new@example.com"));
    let now = s.users.find("u1").await.map(|u| u.user.email);
    assert_eq!(now.as_deref(), Ok("new@example.com"));
    let queued = f.outbox.queued();
    assert_eq!(
        queued.last(),
        Some(&("ann@example.com".to_string(), "email_changed".to_string()))
    );
    // Issue #1001: both messages to the old address say when in the zone the person chose.
    crate::testing::assert_says_when_in_yangon(&f, "email_change_notice");
    crate::testing::assert_says_when_in_yangon(&f, "email_changed");
    assert_eq!(actions(&f), ["email_change_requested", "email_changed"]);
    // A second use of the link fails.
    let again = s.account.confirm_email_change(&secret, from()).await;
    assert!(matches!(again, Err(ApiError::InvalidToken)));
}

#[tokio::test]
async fn a_newer_request_replaces_the_older_one() {
    let (s, f, acc) = with_ann().await;
    let first = s
        .account
        .request_email_change(&acc, "first@example.com", password(PASSWORD))
        .await;
    assert!(first.is_ok());
    let first_secret = secret_of(&f);
    let second = s
        .account
        .request_email_change(&acc, "second@example.com", password(PASSWORD))
        .await;
    assert!(second.is_ok());
    let old = s.account.confirm_email_change(&first_secret, from()).await;
    assert!(
        matches!(old, Err(ApiError::InvalidToken)),
        "the older link is dead"
    );
    let applied = s.account.confirm_email_change(&secret_of(&f), from()).await;
    assert_eq!(applied.as_deref(), Ok("second@example.com"));
}

#[tokio::test]
async fn an_address_that_is_the_same_or_not_valid_is_refused_with_the_field_named() {
    let (s, _f, acc) = with_ann().await;
    for bad in [
        "ann@example.com",
        " ANN@example.com",
        "a b@c",
        "x@",
        "a@example.com\r\nBcc: z@z.zz",
    ] {
        let r = s
            .account
            .request_email_change(&acc, bad, password(PASSWORD))
            .await;
        let fields = r.err().map(|e| e.field_errors()).unwrap_or_default();
        assert_eq!(
            fields.first().map(|e| e.field.as_str()),
            Some("email"),
            "{bad:?}"
        );
    }
}

#[tokio::test]
async fn a_link_for_something_else_does_not_change_an_address_and_is_not_used_up() {
    let (s, f, _acc) = with_ann().await;
    assert_eq!(
        s.auth.request_reset("ann@example.com", from()).await,
        Ok(())
    );
    let reset = f.outbox.last_link("reset").unwrap_or_default();
    let secret = reset.rsplit("token=").next().unwrap_or("").to_string();
    let wrong = s.account.confirm_email_change(&secret, from()).await;
    assert!(matches!(wrong, Err(ApiError::InvalidToken)));
    // The reset link still works for what it is for.
    let set = s
        .auth
        .set_password(&secret, "another long passphrase here", from())
        .await;
    assert_eq!(set, Ok(()));
}

#[tokio::test]
async fn without_email_the_request_says_so_before_anything_is_stored() {
    let (s, f, acc) = with_ann().await;
    f.outbox.set_ready(false);
    let r = s
        .account
        .request_email_change(&acc, "new@example.com", password(PASSWORD))
        .await;
    assert!(matches!(r, Err(ApiError::Conflict(_))), "{r:?}");
    assert!(f.one_time.hashes().is_empty(), "no pending change was kept");
}

#[tokio::test]
async fn patching_your_own_email_is_refused_and_an_administrator_may_change_anothers() {
    use crate::users::{Invite, UserPatch};
    let (s, _f, acc) = with_ann().await;
    let own = UserPatch {
        email: Some("new@example.com".into()),
        ..Default::default()
    };
    let refused = s.users.update("u1", &own, &acc).await;
    let fields = refused.err().map(|e| e.field_errors()).unwrap_or_default();
    assert_eq!(fields.first().map(|e| e.field.as_str()), Some("email"));
    // The same address (in another case) is no change, so it is no problem.
    let same = UserPatch {
        email: Some(" ANN@example.com ".into()),
        first_name: Some("Annie".into()),
        ..Default::default()
    };
    assert!(s.users.update("u1", &same, &acc).await.is_ok());
    // An administrator edits somebody else's account, address included.
    let by_admin = UserPatch {
        email: Some("ann.new@example.com".into()),
        ..Default::default()
    };
    assert!(s
        .users
        .update("u1", &by_admin, &Caller::system(None))
        .await
        .is_ok());
    let now = s.users.find("u1").await.map(|u| u.user.email);
    assert_eq!(now.as_deref(), Ok("ann.new@example.com"));
    // A bad address in an invite names the field.
    let bad = Invite {
        email: "a b@c".into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec![],
    };
    let r = s.users.invite(bad, &Caller::system(None)).await;
    let fields = r.err().map(|e| e.field_errors()).unwrap_or_default();
    assert_eq!(fields.first().map(|e| e.field.as_str()), Some("email"));
}
