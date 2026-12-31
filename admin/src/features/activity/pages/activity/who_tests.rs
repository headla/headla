//! What the names beside another subject ask the server for (issue #1574): the people, the roles, the API tokens and the log of changes. The
//! closest test is `reading_is_known_only_from_known_abilities_and_an_unknown_is_never_closed` (`app/state/rights.rs`); it cannot be
//! extended, because it says who may read, and this which requests are sent.

use super::*;
use crate::api::fake;
use crate::app::state::AbilitiesRead;
use crate::features::access::api as access_api;
use crate::features::activity::{api as activity_api, Logged};
use dioxus::prelude::*;
use headla_wire::access::Role;
use serde_json::{json, Value};

/// The first entry of the log, which is about the API token `t-1`.
fn entry() -> Value {
    json!({"id": 1, "action": "create", "user": "u-1", "timestamp": "", "collection": "api_tokens", "item": "t-1"})
}

/// What a person who may read `on` and nothing else is told of the people, the roles, the tokens and the log when the server answers each read
/// with `status`: how many of the first three, and the log's latest change; and the paths that were asked for.
fn told(on: &str, status: u16, rows: Value) -> ([usize; 3], Logged, Vec<String>) {
    let may = json!({"superuser": false, "max_limit": 1000, "granted": [{"on": on, "privileges": ["select"]}]});
    let may = serde_json::from_value(may).expect("the abilities");
    fake::answer(status, json!({ "data": rows, "detail": "Refused." }));
    let entries = [serde_json::from_value(entry()).expect("the entry")];
    let done = fake::run(|mut st| async move {
        st.abilities.set(Some(AbilitiesRead::Known(may)));
        let (users, tokens) = named_by(st, &entries).await;
        let roles = access_api::to_name(st).await;
        let changed = Logged::ask(st, activity_api::latest_of_role(st, "r-1")).await;
        (
            [users.map_or(0, |u| u.len()), roles.len(), tokens.len()],
            changed,
        )
    });
    let (counts, changed) = done.expect("the reads ended");
    let paths = fake::asked().into_iter().map(|a| a.path);
    let paths = paths.map(|p| p.split('?').next().unwrap_or_default().to_string());
    (counts, changed, paths.collect())
}

#[test]
fn only_what_the_person_may_read_is_asked_for() {
    for (on, path, counts, row) in [
        ("headla:users", "/users", [1, 0, 0], json!(User::default())),
        ("headla:roles", "/roles", [0, 1, 0], json!(Role::default())),
        (
            "headla:tokens",
            "/tokens",
            [0, 0, 1],
            json!(ApiToken::default()),
        ),
    ] {
        let found = told(on, 200, json!([row]));
        assert_eq!(found, (counts, Logged::Unknown, vec![path.to_string()]));
    }
    let (counts, changed, asked) = told("headla:activity", 200, json!([entry()]));
    assert_eq!((counts, asked), ([0, 0, 0], vec!["/activity".to_string()]));
    assert!(matches!(changed, Logged::At(e) if e.item == "t-1"));
    let (_, changed, _) = told("headla:activity", 200, json!([]));
    assert_eq!(changed, Logged::Never, "a log without an entry was read");
}

#[test]
fn a_read_that_is_refused_all_the_same_names_nobody() {
    for on in [
        "headla:users",
        "headla:roles",
        "headla:tokens",
        "headla:activity",
    ] {
        let (counts, changed, asked) = told(on, 403, Value::Null);
        assert_eq!(
            (counts, changed, asked.len()),
            ([0, 0, 0], Logged::Unknown, 1),
            "{on}"
        );
    }
}
