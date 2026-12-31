//! What the admin does with the caller's own session after the answer of a change (#786): a renewed token is kept even when
//! the answer is a refusal, and the answer of a change of another person is never read as the caller's own session.
//!
//! A new file: the closest test is `an_ended_session_signs_out_and_the_sign_in_page_says_the_change_was_saved` in
//! after_save_tests.rs, whose setup (`after_answer`) these share; that file is near the 300-line limit.

use super::tests::after_answer;
use super::*;
use serde_json::json;

#[test]
fn a_renewed_token_is_kept_before_a_failed_later_step_is_refused() {
    let problem = json!({"status": 500, "code": "INTERNAL_ERROR", "detail": "The rebuild failed.", "saved": true,
        "session": {"access_token": "a3", "expires": 900}});
    let (paths, r, signed_in, token, _, _) = after_answer(("DELETE", "/roles/r1"), 500, problem);
    assert_eq!(
        paths,
        [("DELETE".to_string(), "/roles/r1".to_string())],
        "no sign-out"
    );
    assert!(r.is_err(), "the failed step is refused: {r:?}");
    assert_eq!(
        (signed_in, token.as_deref()),
        (true, Some("a3")),
        "the new token is kept"
    );
}

#[test]
fn the_answer_of_a_change_of_another_person_never_touches_the_callers_session() {
    let ended = json!({"data": {"id": "u2", "session": "ended"}});
    let (paths, r, signed_in, token, shown, _) = after_answer(("PATCH", "/users/u2"), 200, ended);
    assert_eq!(paths.len(), 1, "no sign-out: {paths:?}");
    assert!(r.is_ok(), "{r:?}");
    assert_eq!((signed_in, token.as_deref()), (true, Some("old")));
    assert!(shown.is_empty(), "{shown:?}");
    let renewed = json!({"data": {"id": "u2", "session": {"access_token": "t2", "expires": 900}}});
    let (_, _, _, token, _, _) = after_answer(("PATCH", "/users/u2"), 200, renewed);
    assert_eq!(
        token.as_deref(),
        Some("old"),
        "another person's field is not a token"
    );
}

#[test]
fn only_a_change_of_the_signed_in_person_is_their_own() {
    for (path, me) in [
        ("/users/me", None),
        ("/users/u1", Some("u1")),
        ("/users/me", Some("u1")),
    ] {
        assert!(!of_another_person(("PATCH", path), me), "{path} {me:?}");
    }
    for (path, me) in [("/users/u2", Some("u1")), ("/users/u1", None)] {
        assert!(of_another_person(("PATCH", path), me), "{path} {me:?}");
    }
    assert!(!of_another_person(
        ("POST", "/auth/password/change"),
        Some("u1")
    ));
    assert!(!of_another_person(("DELETE", "/roles/r1"), Some("u1")));
}
