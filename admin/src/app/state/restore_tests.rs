//! What the admin does with the answer to its first question, whether an earlier visit left a session (issue #1948): only a refusal leads to
//! the plain sign-in page. Any other failure is told, and asking again signs the person in.

// The closest test is `a_renewal_the_server_could_not_answer_keeps_the_session_for_the_next_request` (`api/renewal_tests.rs`); it cannot be
// extended, because it renews a session the page holds, and these start with none.

use super::AppState;
use crate::api::fake;
use serde_json::{json, Value};

/// A start: what it told, whether a session is kept and whether the person is signed in.
type Started = (Result<(), String>, bool, bool);

async fn start(st: AppState) -> Started {
    let told = st.restore().await;
    (told, st.token().is_some(), st.signed_in())
}

/// An access token for the refresh cookie.
fn renewed() {
    fake::answer(200, json!({"data": {"access_token": "a", "expires": 900}}));
}

/// The person; one who still has to set up two-factor sign-in, so nothing else is read.
fn person() {
    fake::answer(
        200,
        json!({"data": {"id": "u1", "two_factor_setup_required": true}}),
    );
}

fn problem(detail: &str) -> Value {
    json!({"code": "ANY", "detail": detail})
}

fn paths() -> Vec<String> {
    fake::asked().into_iter().map(|a| a.path).collect()
}

#[test]
fn a_start_the_server_could_not_answer_is_told_and_the_next_try_signs_in() {
    for (status, detail) in [
        (429, "Too many requests. Try again soon."),
        (500, "Something failed on the server."),
        (503, "The server is busy."),
    ] {
        fake::answer(status, problem(detail));
        renewed();
        person();
        let done = fake::run(|st| async move { (start(st).await, st.ready(), start(st).await) });
        let (first, ready, second) = done.expect("both starts ended");
        assert_eq!(first, (Err(detail.into()), false, false), "{status}");
        assert!(ready, "the page is drawn after a {status}");
        assert_eq!(second, (Ok(()), true, true), "trying again after {status}");
        assert_eq!(paths(), ["/auth/refresh", "/auth/refresh", "/users/me"]);
    }
}

#[test]
fn a_start_without_a_connection_is_told() {
    // No answer is lined up: the request itself fails, as without a network.
    let done = fake::run(start).expect("the start ended");
    assert_eq!(
        done,
        (
            Err("no answer lined up for POST /auth/refresh".into()),
            false,
            false
        )
    );
}

#[test]
fn a_refused_start_leads_to_the_sign_in_page_without_a_word() {
    for status in [401, 403] {
        fake::answer(status, problem("Invalid token."));
        assert_eq!(fake::run(start), Some((Ok(()), false, false)), "{status}");
    }
}

#[test]
fn a_person_who_could_not_be_read_after_the_renewal_is_told_unless_they_were_refused() {
    let told = || Some((Err("Not now.".to_string()), false, false));
    // Refused as expired, the token is renewed once more.
    for (answers, want) in [
        (vec![429], told()),
        (vec![503], told()),
        (vec![401, 503], told()),
        (vec![401, 401], Some((Ok(()), false, false))),
        (vec![403], Some((Ok(()), false, false))),
    ] {
        renewed();
        for status in &answers {
            fake::answer(*status, problem("Not now."));
        }
        assert_eq!(fake::run(start), want, "{answers:?}");
    }
}
