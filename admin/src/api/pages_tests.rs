//! A list read page by page (issues #1633 and #1656). The closest test is `the_role_list_asks_for_built_in_roles_first_then_by_name`
//! (`features/access/api_tests.rs`); it cannot be extended, because it is about the order the roles are asked for in, and its list fits into one answer.

use super::*;
use crate::api::fake;
use crate::app::state::AbilitiesRead;
use crate::features::{access, users};
use dioxus::prelude::WritableExt;
use headla_wire::access::Role;
use headla_wire::access_abilities::Abilities;
use serde_json::{json, Value};

/// What `call` gives on a server whose answers hold `most` entries, and the paths it asked for.
fn holding<T, F>(most: u64, call: impl FnOnce(AppState) -> F) -> (T, Vec<String>)
where
    F: std::future::Future<Output = T>,
{
    let done = fake::run(|mut st| {
        st.abilities.set(Some(AbilitiesRead::Known(Abilities {
            superuser: true,
            max_limit: most,
            ..Abilities::default()
        })));
        call(st)
    });
    let paths = fake::asked().into_iter().map(|a| a.path).collect();
    (done.expect("the list was read"), paths)
}

fn entries(ids: &[&str]) -> Value {
    let rows: Vec<Value> = ids.iter().map(|id| json!({"id": id})).collect();
    json!({"data": rows})
}

fn ids(list: &[headla_wire::users::User]) -> Vec<&str> {
    list.iter().map(|u| u.id.as_str()).collect()
}

/// The request for the people from `offset` on, two at a time.
fn two_from(offset: usize) -> String {
    format!("/users?limit=2&offset={offset}")
}

/// Line up one answer of people for each of `pages`.
fn answer_pages(pages: &[&[&str]]) {
    for page in pages {
        fake::answer(200, entries(page));
    }
}

#[test]
fn people_and_roles_are_read_to_the_first_page_that_is_not_full() {
    // The pages before the last one are read once more, to see that nobody of them was deleted meanwhile.
    answer_pages(&[&["a", "b"], &["c", "d"], &["e"], &["a", "b"], &["c", "d"]]);
    let (people, asked) = holding(2, |st| users::api::sorted(st, Some("-email".into())));
    assert_eq!(ids(&people.unwrap()), ["a", "b", "c", "d", "e"]);
    let page = |from: u32| format!("/users?sort=-email&limit=2&offset={from}");
    assert_eq!(asked, [0, 2, 4, 0, 2].map(page));

    // A list that fits is one request; one that fills its page exactly needs a second to know that it ended.
    answer_pages(&[&["a"]]);
    let (people, asked) = holding(2, users::api::listed);
    assert_eq!(ids(&people.unwrap()), ["a"]);
    assert_eq!(asked, [two_from(0)]);
    let role = |id: &str| Role {
        id: id.into(),
        ..Role::default()
    };
    let full = json!({"data": [role("r"), role("s")]});
    for page in [full.clone(), json!({"data": []}), full] {
        fake::answer(200, page);
    }
    let (roles, asked) = holding(2, access::api::all);
    let roles: Vec<String> = roles.unwrap().into_iter().map(|r| r.id).collect();
    assert_eq!(roles, ["r", "s"]);
    let page = |from: u32| format!("/roles?sort=kind,name&limit=2&offset={from}");
    assert_eq!(asked, [0, 2, 0].map(page));
}

#[test]
fn a_list_that_changed_between_two_pages_is_read_again_and_a_refused_page_is_no_short_list() {
    // The list is a, b, c, d and each answer is what the server holds at that moment. After the first page: "a" is deleted, so "c" would
    // be left out; "a" is deleted and "c" moves to the front, so "b" and the length of the page look right; everybody from "b" on is
    // deleted; "c" moves to the front, so "b" comes twice.
    let changed: [(&[&[&str]], &[usize]); 4] = [
        (&[&["a", "b"], &["d"], &["b", "c"]], &[0, 2, 0]),
        (&[&["a", "b"], &["d"], &["c", "b"]], &[0, 2, 0]),
        (&[&["a", "b"], &[], &["a"]], &[0, 2, 0]),
        (&[&["a", "b"], &["b", "d"]], &[0, 2]),
    ];
    for (first, read) in changed {
        answer_pages(first);
        answer_pages(&[&["b", "c"], &["d"], &["b", "c"]]);
        let (people, asked) = holding(2, users::api::listed);
        assert_eq!(ids(&people.unwrap()), ["b", "c", "d"], "{first:?}");
        let from: Vec<String> = read
            .iter()
            .chain(&[0, 2, 0])
            .map(|n| two_from(*n))
            .collect();
        assert_eq!(asked, from, "{first:?}");
    }

    answer_pages(&[&["a", "b"]]);
    let refusal = json!({"code": "PERMISSION_DENIED", "detail": "Your role can't do this."});
    fake::answer(403, refusal.clone());
    let (people, _) = holding(2, users::api::listed);
    assert_eq!(people.unwrap_err().code, "PERMISSION_DENIED");

    answer_pages(&[&["a", "b"], &["c"]]);
    fake::answer(403, refusal);
    let (people, _) = holding(2, users::api::listed);
    assert_eq!(people.unwrap_err().code, "PERMISSION_DENIED");
}

/// The closest test is the one above; it cannot be extended, because its pages hold two people.
#[test]
fn a_deletion_between_two_pages_of_one_entry_is_noticed_too() {
    // "a" is deleted after it was read, so the second page is "c" and "b" would be left out.
    answer_pages(&[&["a"], &["c"], &[], &["b"], &["c"]]);
    answer_pages(&[&["b"], &["c"], &[], &["b"], &["c"]]);
    let (people, asked) = holding(1, users::api::listed);
    assert_eq!(ids(&people.unwrap()), ["b", "c"]);
    let page = |from: u32| format!("/users?limit=1&offset={from}");
    assert_eq!(asked, [0, 1, 2, 0, 1, 0, 1, 2, 0, 1].map(page));
}

/// The closest test is `a_list_that_changed_between_two_pages_…`; it cannot be extended, because here the list is not read again.
#[test]
fn people_who_only_changed_places_in_the_pages_read_before_are_no_reason_to_read_again() {
    answer_pages(&[&["a", "b"], &["c", "d"], &["e"], &["c", "a"], &["b", "d"]]);
    let (people, asked) = holding(2, users::api::listed);
    assert_eq!(ids(&people.unwrap()), ["a", "b", "c", "d", "e"]);
    assert_eq!(asked, [0, 2, 4, 0, 2].map(two_from));
}

#[test]
fn a_list_that_never_stands_still_is_an_error_and_no_short_list() {
    for _ in 0..5 {
        answer_pages(&[&["a", "b"], &["d"], &["b", "c"]]);
    }
    let (people, asked) = holding(2, users::api::listed);
    let said = "The list changed again and again while it was read. Try again.";
    assert_eq!(people.unwrap_err().message, said);
    assert_eq!(asked.len(), 15);
}

#[test]
fn a_list_is_asked_for_at_once_when_the_server_does_not_say_how_much_an_answer_holds() {
    answer_pages(&[&["a", "b"]]);
    let (people, asked) = holding(0, users::api::listed);
    assert_eq!(
        (people.unwrap().len(), asked),
        (2, vec!["/users".to_string()])
    );
}

#[test]
fn the_most_an_answer_holds_is_asked_for_first_while_it_is_not_known() {
    let asked_with = |read: Option<AbilitiesRead>| {
        let people = fake::run(|mut st| {
            st.abilities.set(read);
            users::api::listed(st)
        });
        let paths: Vec<String> = fake::asked().into_iter().map(|a| a.path).collect();
        (people.unwrap().unwrap().len(), paths)
    };
    let first = "/users/me/abilities".to_string();
    for read in [None, Some(AbilitiesRead::Failed)] {
        let abilities = json!({"superuser": true, "granted": [], "max_limit": 2});
        fake::answer(200, json!({ "data": abilities }));
        answer_pages(&[&["a", "b"], &["c"], &["a", "b"]]);
        let paths = vec![first.clone(), two_from(0), two_from(2), two_from(0)];
        assert_eq!(asked_with(read.clone()), (3, paths));

        // When the server does not say, the list is asked for at once: a short one is answered.
        fake::answer(500, json!({"code": "INTERNAL", "detail": "Down."}));
        answer_pages(&[&["a", "b"]]);
        let paths = vec![first.clone(), "/users".to_string()];
        assert_eq!(asked_with(read), (2, paths));
    }
}
