//! Password reset and one-time links with fake repositories: the same answer in the
//! same time for every address, a message queued only for an active account, a link
//! that works once, and the rules around it (ASVS V2.5).

use super::RESET_FLOOR;
use crate::testing::{from, Fakes};
use crate::Services;
use headla_core::*;
use std::time::{Duration, Instant};

/// Services with Ann (active), Sam (suspended) and Ivy (invited).
async fn with_people() -> (Services, Fakes) {
    let people = [
        ("u3", "ivy@example.com", "invited"),
        ("u1", "ann@example.com", "active"),
        ("u2", "sam@example.com", "suspended"),
    ];
    crate::testing::with_people("old password 1", &people).await
}

/// The secret in the last reset link.
fn secret_of(f: &Fakes) -> String {
    let link = f.outbox.last_link("reset").unwrap_or_default();
    link.rsplit("token=").next().unwrap_or("").to_string()
}

#[tokio::test]
async fn a_known_and_an_unknown_address_get_the_same_answer_but_only_a_known_one_gets_a_message() {
    let (s, f) = with_people().await;
    for (i, email) in ["ann@example.com", "nobody@example.com", "ANN@example.com "]
        .iter()
        .enumerate()
    {
        let answer = s
            .auth
            .request_reset(email, from(&format!("1.1.1.{i}")))
            .await;
        assert_eq!(answer, Ok(()), "{email}");
    }
    let queued = f.outbox.queued();
    assert_eq!(
        queued,
        vec![
            ("ann@example.com".to_string(), "reset".to_string()),
            ("ann@example.com".to_string(), "reset".to_string())
        ],
        "none for the unknown address"
    );
    let link = f.outbox.last_link("reset").unwrap_or_default();
    assert!(
        link.starts_with("http://127.0.0.1:8800/admin/set-password#token="),
        "{link}"
    );
}

#[tokio::test]
async fn a_suspended_or_not_yet_invited_account_gets_no_reset_message_and_the_same_answer() {
    let (s, f) = with_people().await;
    for (i, email) in ["sam@example.com", "ivy@example.com"].iter().enumerate() {
        assert_eq!(
            s.auth
                .request_reset(email, from(&format!("2.2.2.{i}")))
                .await,
            Ok(())
        );
    }
    assert!(f.outbox.queued().is_empty());
}

#[tokio::test]
async fn every_request_takes_at_least_the_floor_known_account_or_not() {
    let (s, _f) = with_people().await;
    let mut took = vec![];
    for (i, email) in ["ann@example.com", "nobody@example.com"].iter().enumerate() {
        let started = Instant::now();
        let _ = s
            .auth
            .request_reset(email, from(&format!("3.3.3.{i}")))
            .await;
        took.push(started.elapsed());
    }
    let (known, unknown) = (took[0], took[1]);
    assert!(
        known >= RESET_FLOOR && unknown >= RESET_FLOOR,
        "{known:?} {unknown:?}"
    );
    let gap = known.max(unknown) - known.min(unknown);
    assert!(
        gap < Duration::from_millis(150),
        "{known:?} against {unknown:?}"
    );
}

#[tokio::test]
async fn nothing_is_queued_when_email_is_not_set_up_and_the_answer_is_unchanged() {
    let (s, f) = with_people().await;
    f.outbox.set_ready(false);
    assert_eq!(
        s.auth
            .request_reset("ann@example.com", from("4.4.4.4"))
            .await,
        Ok(())
    );
    assert!(f.outbox.queued().is_empty());
}

// Closest test: `a_known_and_an_unknown_address_get_the_same_answer_…`; it cannot be extended because it
// asserts on the queue only, and this one needs the lookup itself (`start_reset`, whose error is only logged).
#[tokio::test]
async fn an_address_with_a_nul_character_starts_no_reset_and_is_no_server_error() {
    let (s, f) = with_people().await;
    let answer = s
        .auth
        .start_reset("a\0@example.com", &from("5.5.5.5"))
        .await;
    assert_eq!(answer, Ok(()), "the lookup must not be reached");
    assert_eq!(
        s.auth
            .request_reset("a\0@example.com", from("5.5.5.6"))
            .await,
        Ok(())
    );
    assert!(f.outbox.queued().is_empty());
}

#[tokio::test]
async fn the_link_sets_the_password_once_ends_sessions_and_tells_the_person() {
    let (s, f) = with_people().await;
    let old = s
        .auth
        .login("ann@example.com", "old password 1", from("5.5.5.5"))
        .await;
    let Ok(old) = old else {
        panic!("sign-in failed")
    };
    // Issue #747: removing the rows fails, and the session ends all the same (the raised version ends it).
    f.sessions
        .fail_delete
        .store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(!f
        .sessions
        .sessions
        .lock()
        .map(|m| m.is_empty())
        .unwrap_or(true));
    let _ = s
        .auth
        .request_reset("ann@example.com", from("5.5.5.5"))
        .await;
    let secret = secret_of(&f);
    f.users.choose_zone("u1", "Asia/Yangon");
    assert_eq!(
        s.auth
            .set_password(&secret, "brand new pass 2", from("5.5.5.5"))
            .await,
        Ok(())
    );
    // Single use.
    let again = s
        .auth
        .set_password(&secret, "another pass 3", from("5.5.5.5"))
        .await;
    assert_eq!(again, Err(ApiError::InvalidToken));
    let renewal = s.auth.refresh(&old.refresh_token).await;
    assert!(matches!(renewal, Err(ApiError::InvalidToken)), "renewed");
    // The new password works, the old one does not, and every session ended.
    assert!(s
        .auth
        .login("ann@example.com", "brand new pass 2", from("5.5.5.6"))
        .await
        .is_ok());
    let stale = s
        .auth
        .login("ann@example.com", "old password 1", from("5.5.5.7"))
        .await;
    assert_eq!(stale.err(), Some(ApiError::InvalidCredentials));
    let templates: Vec<String> = f.outbox.queued().into_iter().map(|q| q.1).collect();
    assert_eq!(templates, ["reset", "password_changed"]);
    crate::testing::assert_says_when_in_yangon(&f, "password_changed");
}

#[tokio::test]
async fn a_password_that_breaks_the_rules_does_not_use_the_link_up() {
    let (s, f) = with_people().await;
    let _ = s
        .auth
        .request_reset("ann@example.com", from("6.6.6.6"))
        .await;
    let secret = secret_of(&f);
    let weak = s.auth.set_password(&secret, "short", from("6.6.6.6")).await;
    assert!(matches!(weak, Err(ApiError::Invalid(_))), "{weak:?}");
    assert_eq!(
        s.auth
            .set_password(&secret, "long enough 123", from("6.6.6.6"))
            .await,
        Ok(())
    );
}

#[tokio::test]
async fn an_expired_or_made_up_link_is_refused_the_same_way() {
    let (s, f) = with_people().await;
    let _ = s
        .auth
        .request_reset("ann@example.com", from("7.7.7.7"))
        .await;
    let secret = secret_of(&f);
    f.one_time.expire_all();
    for token in [secret.as_str(), "0000", "", "../../etc"] {
        let r = s
            .auth
            .set_password(token, "long enough 123", from("7.7.7.7"))
            .await;
        assert_eq!(r, Err(ApiError::InvalidToken), "{token:?}");
    }
}

#[tokio::test]
async fn a_new_request_replaces_the_old_link() {
    let (s, f) = with_people().await;
    let _ = s
        .auth
        .request_reset("ann@example.com", from("8.8.8.1"))
        .await;
    let first = secret_of(&f);
    let _ = s
        .auth
        .request_reset("ann@example.com", from("8.8.8.2"))
        .await;
    let second = secret_of(&f);
    assert_ne!(first, second);
    let old = s
        .auth
        .set_password(&first, "long enough 123", from("8.8.8.3"))
        .await;
    assert_eq!(old, Err(ApiError::InvalidToken));
    assert_eq!(
        s.auth
            .set_password(&second, "long enough 123", from("8.8.8.3"))
            .await,
        Ok(())
    );
}

#[tokio::test]
async fn too_many_requests_for_one_email_are_slowed_down_known_or_not() {
    let (s, _f) = with_people().await;
    let mut last = Ok(());
    for i in 0..=PER_EMAIL.free {
        last = s
            .auth
            .request_reset("nobody@example.com", from(&format!("9.9.9.{i}")))
            .await;
    }
    assert_eq!(last, Ok(()), "the free requests are answered");
    let locked = s
        .auth
        .request_reset("nobody@example.com", from("9.9.8.8"))
        .await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "{locked:?}"
    );
    // Sign-in has its own counters: it is not locked by reset requests.
    let signin = s
        .auth
        .login("ann@example.com", "old password 1", from("9.9.8.9"))
        .await;
    assert!(signin.is_ok());
}

#[tokio::test]
async fn guessing_links_is_slowed_down_per_address() {
    let (s, _f) = with_people().await;
    for i in 0..=PER_EMAIL.free {
        let r = s
            .auth
            .set_password(&format!("guess{i}"), "long enough 123", from("10.0.0.1"))
            .await;
        assert_eq!(r, Err(ApiError::InvalidToken), "try {i}");
    }
    let locked = s
        .auth
        .set_password("guess", "long enough 123", from("10.0.0.1"))
        .await;
    assert!(
        matches!(locked, Err(ApiError::TooManyAttempts(_))),
        "{locked:?}"
    );
}
