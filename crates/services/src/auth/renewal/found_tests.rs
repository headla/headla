//! What the renewal's look-up says it found (issue #751): the gate keeps an attempt only for a token no session holds, so the found
//! value must tell a current token from one whose session may no longer renew, even though neither counts.
//!
//! The closest test is `a_raised_token_version_ends_the_session_for_the_browser_renewal_and_the_race_grace` in renewal_tests.rs,
//! which refuses a session that may no longer renew. It cannot be extended: it sits in a sibling module of `renewal`, where the
//! private look-up and its found value cannot be seen, and that file is near the 300-line limit. Both answers count nothing at the
//! gate, so only the found value shows the difference.

use super::{Renewal, TokenMatch};
use crate::auth::timeout_tests::{sign_in, with_ann, BROWSER};
use crate::testing::{logs, Fakes};
use crate::Services;
use headla_core::*;
use std::sync::atomic::Ordering;

#[tokio::test]
async fn a_current_token_is_found_current_and_one_whose_person_may_no_longer_renew_is_found_ended()
{
    let (s, f) = with_ann().await;
    let t = sign_in(&s, true).await;
    let renewed = s.auth.renew_token(&t.refresh_token).await;
    assert_eq!(renewed.found, Some(TokenMatch::Current), "a right token");
    let Ok(next) = renewed.answer else {
        panic!("a right token was refused: {:?}", renewed.answer.err())
    };
    // The account is no longer active: its session's current token is refused, as a session that ended.
    f.users.users.lock().expect("the fake's people")[0].status = "suspended".into();
    let refused = s.auth.renew_token(&next.refresh_token).await;
    assert!(
        matches!(refused.answer, Err(ApiError::InvalidToken)),
        "{:?}",
        refused.answer
    );
    assert_eq!(
        refused.found,
        Some(TokenMatch::Ended),
        "a session that may no longer renew"
    );
}

// Issue #853. The closest test is the one above, which reads the found value of current and ended tokens; it cannot be extended:
// this case needs the fake's read fault and the browser renewal, and a token the renewal replaced, which it has none of.
#[tokio::test]
async fn when_the_spent_tokens_cannot_be_read_a_raced_cookie_still_gets_its_access_token() {
    let (s, f) = with_ann().await;
    let (logged, _capture) = logs::capture();
    let t = sign_in(&s, true).await;
    // While the spent tokens can be read, a guess is known to be unknown and does not try the race grace (review of #853).
    let guess = s.auth.renew_in_browser("a guess", BROWSER).await;
    assert_eq!(guess.found, Some(TokenMatch::Unknown), "a guess counts");
    assert_eq!(f.sessions.take_replaced_calls.load(Ordering::SeqCst), 0);
    assert!(s.auth.refresh(&t.refresh_token).await.is_ok());
    f.sessions.fail_spent.store(true, Ordering::SeqCst);
    let raced = s.auth.renew_in_browser(&t.refresh_token, BROWSER).await;
    assert!(
        matches!(raced.answer, Ok(Renewal::Raced(_))),
        "{:?}",
        raced.answer
    );
    assert_eq!(raced.found, Some(TokenMatch::Replaced), "counts nothing");
    // A fault must not open a way around the limit: a token no session holds still counts.
    let guess = s.auth.renew_in_browser("a guess", BROWSER).await;
    assert!(matches!(guess.answer, Err(ApiError::InvalidToken)));
    assert_eq!(guess.found, Some(TokenMatch::Unread), "the read failed");
    assert!(
        guess.found.is_some_and(TokenMatch::counts),
        "a guess counts"
    );
    only_a_failed_grace_is_logged(&s, &f, &logged).await;
}

/// The guess the grace refused (no replaced token is held by that digest) is an ordinary refusal, never logged as a failed grace
/// (the log stays free of what any caller can cause); a grace that could not be tried is logged, and the guess is still refused.
async fn only_a_failed_grace_is_logged(s: &Services, f: &Fakes, logged: &logs::Logged) {
    let grace = |l: &logs::Logged| {
        logs::names(l)
            .into_iter()
            .filter(|n| n == "renewal_grace_failed")
            .count()
    };
    assert_eq!(grace(logged), 0, "a refused guess is no failed grace");
    f.sessions.fail_grace.store(true, Ordering::SeqCst);
    let guess = s.auth.renew_in_browser("another guess", BROWSER).await;
    assert!(matches!(guess.answer, Err(ApiError::InvalidToken)));
    assert_eq!(guess.found, Some(TokenMatch::Unread), "counts");
    assert_eq!(grace(logged), 1, "the grace could not be tried");
}

// Issue #1251. The closest test is `a_current_token_is_found_current_and_one_whose_person_may_no_longer_renew_is_found_ended` above; it
// cannot be extended: it reads the account of a person who may no longer renew, and here the read itself fails for a moment.
#[tokio::test]
async fn an_account_that_cannot_be_read_for_a_moment_costs_neither_the_token_nor_the_race_grace() {
    let (s, f) = with_ann().await;
    let t = sign_in(&s, true).await;
    let plan = |after| *f.users.fail_get.lock().expect("the plan") = Some(after);
    let pending = || f.users.fail_get.lock().expect("the plan").is_some();
    let renew = |token: String| {
        let auth = &s.auth;
        async move { auth.renew_in_browser(&token, BROWSER).await }
    };
    plan(0);
    let failed = renew(t.refresh_token.clone()).await;
    assert!(matches!(failed.answer, Err(ApiError::Internal(_))));
    assert_eq!((failed.found, pending()), (None, false));
    // The token still works, and gives a new refresh token.
    let Ok(Renewal::New(next)) = renew(t.refresh_token.clone()).await.answer else {
        panic!("the token was lost")
    };
    // A browser that raced its renewal reads the account twice: neither fault ends the grace, which one use still finds.
    for read in [0, 1] {
        plan(read);
        let failed = renew(t.refresh_token.clone()).await;
        assert!(matches!(failed.answer, Err(ApiError::Internal(_))));
        assert!(!pending(), "read {read} came");
    }
    let raced = renew(t.refresh_token.clone()).await.answer;
    assert!(matches!(raced, Ok(Renewal::Raced(_))), "{raced:?}");
    let kept = renew(next.refresh_token).await.answer;
    assert!(matches!(kept, Ok(Renewal::New(_))), "{kept:?}");
}

/// Another request of Ann, sent while a renewal of her session is under way: a save of hers raises her token version, and with `keep`
/// the session moves to it, as her own change of her password does.
fn a_save_meanwhile(f: &Fakes, keep: bool) {
    let (users, sessions) = (f.users.clone(), f.sessions.clone());
    let save = move || {
        users.change("u1", |ann| ann.token_version += 1);
        let version = users.users.lock().expect("the people")[0].token_version;
        let own = sessions.sessions.lock().expect("the sessions");
        let id = own.values().next().expect("the session").id.clone();
        drop(own);
        assert!(!keep || sessions.carry("u1", &id, version), "it moved");
    };
    *f.sessions.meanwhile.lock().expect("the plan") = Some(Box::new(save));
}

// Issue #1398. The closest test is the one above, whose faults all come before anything else changes; it is at the function length
// limit, and here a save of the person comes between the reads and the use of the token, so the renewal reads again.
#[tokio::test]
async fn a_save_during_a_renewal_whose_next_read_fails_costs_neither_the_token_nor_the_race_grace()
{
    let (s, f) = with_ann().await;
    let mut token = sign_in(&s, true).await.refresh_token;
    let plan = |after| *f.users.fail_get.lock().expect("the plan") = Some(after);
    let pending = || f.users.fail_get.lock().expect("the plan").is_some();
    for browser in [false, true] {
        a_save_meanwhile(&f, true);
        plan(1);
        let failed = match browser {
            true => s.auth.renew_in_browser(&token, BROWSER).await.map(|_| ()),
            false => s.auth.renew_token(&token).await.map(|_| ()),
        };
        assert!(matches!(failed.answer, Err(ApiError::Internal(_))));
        assert_eq!((failed.found, pending()), (None, false), "{browser}");
        // The same token renews, also when another save comes in between, and the access token carries the new version.
        a_save_meanwhile(&f, true);
        let next = s.auth.refresh(&token).await.expect("the token was lost");
        let who = s.auth.authenticate(Some(&next.access_token), None).await;
        assert!(who.is_ok(), "{browser}: {:?}", who.err());
        a_save_meanwhile(&f, true);
        plan(2);
        let failed = s.auth.renew_in_browser(&token, BROWSER).await;
        assert!(matches!(failed.answer, Err(ApiError::Internal(_))));
        assert!(!pending(), "the last read of the raced use came");
        let raced = s.auth.renew_in_browser(&token, BROWSER).await.answer;
        assert!(matches!(raced, Ok(Renewal::Raced(_))), "{raced:?}");
        token = next.refresh_token;
    }
}

// Issue #1398. The closest test is `a_raised_token_version_ends_the_session_for_the_browser_renewal_and_the_race_grace` in
// renewal_tests.rs; that file is near the 300-line limit, and there the raise comes before the renewal reads anything.
#[tokio::test]
async fn a_raise_between_the_reads_and_the_use_of_the_token_ends_the_session() {
    let (s, f) = with_ann().await;
    for raced in [false, true] {
        let token = sign_in(&s, true).await.refresh_token;
        if raced {
            assert!(s.auth.refresh(&token).await.is_ok());
        }
        a_save_meanwhile(&f, false);
        // A renewal that ended the session knows it without reading what became of the token.
        f.sessions.fail_spent.store(!raced, Ordering::SeqCst);
        let refused = s.auth.renew_in_browser(&token, BROWSER).await;
        assert!(
            matches!(refused.answer, Err(ApiError::InvalidToken)),
            "raced {raced}: {:?}",
            refused.answer
        );
        let known = [TokenMatch::Ended, TokenMatch::Replaced][usize::from(raced)];
        assert_eq!(refused.found, Some(known), "raced {raced}");
        let left = f.sessions.sessions.lock().expect("the sessions").len();
        assert_eq!(left, 0, "raced {raced}: the session is gone");
    }
}

// Issue #1398. The closest test is `a_save_during_a_renewal_whose_next_read_fails_costs_neither_the_token_nor_the_race_grace` above; it is
// at the function length limit, and there the session moves once, not at every try.
#[tokio::test]
async fn a_session_that_moves_at_every_try_is_a_fault_that_keeps_the_token() {
    let (s, f) = with_ann().await;
    let token = sign_in(&s, true).await.refresh_token;
    // The session is a version ahead of the account at each read, as when a new change comes after every one.
    let id = {
        let own = f.sessions.sessions.lock().expect("the sessions");
        own.values().next().expect("the session").id.clone()
    };
    assert!(f.sessions.carry("u1", &id, 1), "it moved");
    let before = f.users.gets.load(Ordering::SeqCst);
    let failed = s.auth.renew_token(&token).await;
    assert!(matches!(failed.answer, Err(ApiError::Internal(_))));
    assert_eq!(failed.found, None);
    assert_eq!(f.users.gets.load(Ordering::SeqCst) - before, 3, "tries");
    f.users.change("u1", |ann| ann.token_version = 1);
    assert!(s.auth.refresh(&token).await.is_ok(), "the token was lost");
}
