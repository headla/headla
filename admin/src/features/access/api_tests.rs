//! Tests of the calls of the access feature: what the admin keeps from the answers to a role delete (issue #727), and the order
//! it asks for the role list in (issue #736).

use super::*;
use crate::api::fake;
use crate::app::state::{AbilitiesRead, Session};
use dioxus::prelude::WritableExt;
use serde_json::{json, Value};

/// Delete the role `r-1` while signed in with the token `old`, the server giving `status` and `body`: (what was asked, the result,
/// the token kept afterwards).
fn delete_answered(status: u16, body: Value) -> (Vec<fake::Asked>, Result<(), String>, String) {
    fake::answer(status, body);
    let done = fake::run(|st| {
        st.save_session(Some(Session {
            access_token: "old".into(),
        }));
        async move {
            let r = remove(st, "r-1").await;
            (r, st.token().map(|s| s.access_token).unwrap_or_default())
        }
    });
    let (r, kept) = done.unwrap_or((Err("the delete never finished".into()), String::new()));
    (fake::asked(), r, kept)
}

// The closest test is `ask_maybe_reads_data_nothing_or_the_refusal` (`api/typed.rs`); it cannot be extended, because it reads the
// answer in general, and this checks which answer to a role delete replaces the person's session.
#[test]
fn a_role_delete_keeps_a_new_token_and_nothing_else() {
    let token = |t: &str| json!({"data": {"access_token": t, "expires": 900}});
    let (asked, r, kept) = delete_answered(200, token("new"));
    assert_eq!(r, Ok(()));
    assert_eq!(kept, "new", "a 200 carries the token of the new session");
    assert_eq!(
        (
            asked[0].method.as_str(),
            asked[0].path.as_str(),
            asked[0].token.as_deref()
        ),
        ("DELETE", "/roles/r-1", Some("old"))
    );
    let (_, r, kept) = delete_answered(204, Value::Null);
    assert_eq!(
        (r, kept.as_str()),
        (Ok(()), "old"),
        "a 204 keeps the session"
    );
    let (_, r, kept) = delete_answered(200, token(""));
    assert_eq!(
        (r, kept.as_str()),
        (Ok(()), "old"),
        "an empty token is ignored"
    );
}

// The closest test is `a_role_delete_keeps_a_new_token_and_nothing_else` above; it cannot be extended, because it checks the answer to a
// delete, and this checks the address of a list read (issue #736).
#[test]
fn the_role_list_asks_for_built_in_roles_first_then_by_name() {
    // The abilities are not read here, so they are asked for first (issue #1656); they do not say how much an answer holds.
    fake::answer(200, json!({"data": {"superuser": false, "granted": []}}));
    fake::answer(200, json!({"data": []}));
    let listed = fake::run(|st| sorted(st, None));
    assert_eq!(listed, Some(Ok(vec![])));
    let asked = fake::asked();
    let paths: Vec<&str> = asked.iter().map(|a| a.path.as_str()).collect();
    assert_eq!(
        paths,
        ["/users/me/abilities", "/roles?sort=kind,name"],
        "the API keeps its stored order, so the admin names its own"
    );
}

/// What a page of people gets of the roles for a person who may read `on` when the server answers with `status`, and how many requests it sent.
fn needed(on: &str, status: u16) -> (Result<usize, String>, usize) {
    let may = json!({"superuser": false, "max_limit": 1000, "granted": [{"on": on, "privileges": ["select"]}]});
    let may = serde_json::from_value(may).expect("the abilities");
    fake::answer(
        status,
        json!({"data": [Role::default()], "detail": "The server is busy."}),
    );
    let done = fake::run(|mut st| async move {
        st.abilities.set(Some(AbilitiesRead::Known(may)));
        needed_roles(st).await.map(|roles| roles.len())
    });
    (done.expect("the read ended"), fake::asked().len())
}

// The closest test is `a_read_that_is_refused_all_the_same_names_nobody` (`activity/pages/activity/who_tests.rs`); it cannot be extended,
// because there a failed read is no error: the names stand beside another subject. Here the page is about them (issue #1802).
#[test]
fn roles_that_cannot_be_read_are_an_error_only_for_a_person_who_may_read_them() {
    assert_eq!(needed("headla:roles", 200), (Ok(1), 1));
    let (failed, asked) = needed("headla:roles", 503);
    assert!(
        failed.is_err_and(|e| e.contains("The server is busy.")) && asked == 1,
        "the page says why"
    );
    assert_eq!(
        needed("headla:users", 503),
        (Ok(0), 0),
        "without the right the roles are not asked for"
    );
}
