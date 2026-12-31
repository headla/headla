//! The session policy says that a change of a person's roles ends their other sessions (issue #574; OWASP ASVS 5.0.0 V7.2.4), and
//! the auth page says that a saved change stays saved when the caller's session cannot be renewed (issue #748).
//!
//! The closest test is `the_pages_are_linked_from_the_readme_and_from_every_asvs_row_they_answer` in security_docs.rs, which
//! reads the same page; that file is at the 300-line limit, so this check lives here.

// Only some of the shared helpers are used here.
#[allow(dead_code)]
mod docs_common;
#[path = "standards_docs/has_test.rs"]
mod has_test;

use docs_common::{read, root, rs_files};
use has_test::has_test;
use std::fs;

/// The page is for readers outside the project and names no test (issue #1627), so what it says is held to its tests here.
fn assert_tests_exist(names: &[&str]) {
    let mut files = vec![];
    rs_files(&root().join("crates"), &mut files);
    let sources: String = files
        .iter()
        .map(|f| fs::read_to_string(f).unwrap_or_default() + "\n")
        .collect();
    for name in names {
        assert!(has_test(&sources, name), "there is no test {name}");
    }
}

fn page() -> String {
    read("docs/security/sessions-and-authorization.md")
}

#[test]
fn the_session_policy_says_that_a_role_change_ends_the_other_sessions() {
    let doc = page();
    let sessions = doc
        .split("## Authorization")
        .next()
        .unwrap_or_default()
        .to_lowercase();
    assert!(
        sessions.contains("a role change ends the person's other sessions"),
        "the Sessions section of docs/security/sessions-and-authorization.md does not say that a role change ends the \
         person's other sessions"
    );
    for said in [
        "raises their token version",
        "new tokens for the session",
        "ends nothing",
    ] {
        assert!(sessions.contains(said), "the page does not say: {said}");
    }
    assert_tests_exist(&[
        "a_change_of_roles_ends_every_session_and_a_change_of_name_or_the_same_roles_does_not",
        "a_person_who_changes_their_own_roles_gets_new_tokens_and_the_old_ones_end",
    ]);
}

// Issue #748. The closest test is `the_session_policy_says_that_a_role_change_ends_the_other_sessions` above; it reads another page
// (docs/security/sessions-and-authorization.md), and the answer of a saved change is described in docs/auth-security.md.
#[test]
fn the_auth_page_says_a_saved_change_stays_saved_when_the_session_cannot_be_renewed() {
    let doc = read("docs/auth-security.md");
    for needed in [
        "A saved change is reported as saved, even when this session cannot be renewed.",
        "`\"session\": \"ended\"`",
        "Saved. Sign in again.",
        "this session is renewed all the same",
    ] {
        assert!(
            doc.contains(needed),
            "docs/auth-security.md does not say {needed}"
        );
    }
    assert_tests_exist(&[
        "an_own_role_change_whose_renewal_fails_answers_with_the_saved_user_and_an_ended_session",
        "a_password_change_whose_renewal_fails_answers_saved_with_an_ended_session",
        "a_role_delete_whose_policy_rebuild_fails_still_gives_the_caller_fresh_tokens",
    ]);
}
