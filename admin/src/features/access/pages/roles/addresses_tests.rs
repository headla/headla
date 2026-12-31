//! Tests of "Allowed addresses" on the Two-factor tab of a role (issue #1370): which roles show the block, what a save sends and what the
//! page reads back, what is shown while a save runs and after its tab was left (issue #1517), and where the server's reason for a refusal is said.
//!
//! New file: the closest tests are `the_switch_is_not_shown_for_the_administrator_and_the_anonymous_role` (`details_switch_tests.rs`),
//! which asks the same question of another setting, and `save_tests.rs`, whose drive of an action against the fake server this uses; both
//! are at their size limit.

use super::super::drive_tests::{changed, drive, ok, refused, Done};
use super::*;
use crate::api::fake::{self, asked, Asked};
use headla_core::access::{ANON_ROLE, AUTHENTICATED_ROLE};
use serde_json::{json, Value};

fn role(id: &str) -> Role {
    Role {
        id: id.into(),
        name: "Staff".into(),
        ..Role::default()
    }
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// The list `items` of the role `r-1` as it is sent.
fn sent(items: &[&str]) -> Addresses {
    Addresses {
        id: "r-1".into(),
        list: list(items),
        ..Addresses::default()
    }
}

/// Save `sent` with the server giving `answer`: the draft afterwards, and the requests that were sent (the drive empties the fake's list
/// at its end).
fn saved(sent: Addresses, answer: (u16, Value)) -> Done<(Option<Addresses>, Vec<Asked>)> {
    drive(vec![answer], |st| {
        let draft = Signal::new(Some(sent.clone()));
        let typed = Signal::new(String::new());
        async move {
            save_now(st, draft, typed, sent).await;
            (draft(), asked())
        }
    })
}

/// A refusal of the server that names `field`.
fn refusal(field: &str, message: &str) -> (u16, Value) {
    let errors = json!([{"field": field, "message": message}]);
    let problem =
        json!({"status": 400, "detail": "Invalid.", "code": "INVALID_VALUE", "errors": errors});
    (400, problem)
}

#[test]
fn the_list_round_trips() {
    let networks = ["203.0.113.0/24", "2001:db8::/32"];
    let done = saved(sent(&networks), ok());
    changed(&done);
    let (_, requests) = done.after;
    let one = (requests[0].method.as_str(), requests[0].path.as_str());
    assert_eq!((requests.len(), one), (1, ("PATCH", "/roles/r-1")));
    assert_eq!(requests[0].body, Some(json!({"ip_allow": networks})));
    // The role as the server gives it back holds the list, and the block reads it.
    let back: Role = serde_json::from_value(
        json!({"id": "r-1", "key": null, "name": "Staff", "admin_access": true, "ip_allow": networks}),
    )
    .unwrap();
    assert_eq!(Addresses::of(&back, &None), sent(&networks));
    // Clearing sends an empty list, which the server reads as "from anywhere".
    let (_, requests) = saved(sent(&[]), ok()).after;
    assert_eq!(requests[0].body, Some(json!({"ip_allow": []})));
}

#[test]
fn the_block_is_not_shown_for_the_public_and_the_signed_in_role() {
    assert!(!addresses_shown(&role(ANON_ROLE)));
    assert!(!addresses_shown(&role(AUTHENTICATED_ROLE)));
    assert!(addresses_shown(&role("r-1")));
}

#[test]
fn a_refused_entry_shows_the_servers_reason() {
    let lock_out = "The list must hold the address you use now: you hold this role, or one based on it, and would lock yourself out.";
    for said in ["\"the office\" is not an IP address or range.", lock_out] {
        let tried = sent(&["the office"]);
        let done = saved(tried.clone(), refusal("ip_allow", said));
        let error = said.to_string();
        // The list stays, open for a change, with the reason.
        assert_eq!(done.after.0, Some(Addresses { error, ..tried }));
        assert_eq!(done.reloads, 0, "a refused list changes nothing");
        assert!(
            done.errors.is_empty(),
            "the reason stands under the input, not in a message: {:?}",
            done.errors
        );
    }
    // A refusal that names no field, or another one, is said under the input with its message.
    for (answer, message) in [
        (refused(), "Your role can't do this."),
        (refusal("name", "Too long."), "Invalid."),
    ] {
        let done = saved(sent(&[]), answer);
        assert_eq!(done.after.0.map(|d| d.error), Some(message.to_string()));
        assert!(done.errors.is_empty(), "{:?}", done.errors);
    }
}

// The closest test is `the_list_round_trips` above; it cannot be extended, because it reads what is sent, and this follows the draft
// through the save and the reload, which would pass the length limit of a function.
#[test]
fn a_saved_list_stays_shown_and_closed_until_the_role_is_read_again() {
    let done = drive(vec![], |st| {
        let now = sent(&["203.0.113.9/24"]);
        let old = role("r-1");
        let draft = Signal::new(None);
        let typed = Signal::new("198.51.100.7".to_string());
        begin(draft, typed, now.clone());
        let (status, body) = ok();
        let on_its_way = now.clone();
        fake::answer_after(status, body, move || {
            assert_eq!(*typed.peek(), "", "the typed text is part of what was sent");
            let shown = Addresses::of(&role("r-1"), &draft.peek());
            assert!(shown.busy() && shown.list == on_its_way.list);
            assert!(!shown.changed(&role("r-1")), "Save is off");
        });
        async move {
            let before = *st.version.peek();
            save_now(st, draft, typed, now.clone()).await;
            // A read of the roles that began before the save ended still has the old list.
            reloaded(draft, before);
            let shown = Addresses::of(&old, &draft.peek());
            assert!(shown.busy() && shown.list == now.list);
            reloaded(draft, *st.version.peek());
            draft()
        }
    });
    assert_eq!(done.after, None, "the role's own list is shown again");
    changed(&done);
}

// The closest test is `a_saved_list_stays_shown_and_closed_until_the_role_is_read_again` above; it cannot be extended, because its draft is
// the one that was saved, and these are drafts a read of the roles has to leave alone.
#[test]
fn a_read_of_the_roles_leaves_an_unsaved_list_alone() {
    let done = drive(vec![], |_| async move {
        let edited = sent(&["203.0.113.0/24"]);
        let open = Signal::new(Some(edited.clone()));
        reloaded(open, 7);
        assert_eq!(open(), Some(edited.clone()));
        let (saving, typed) = (Signal::new(None), Signal::new(String::new()));
        begin(saving, typed, edited);
        reloaded(saving, 7);
        saving().is_some_and(|d: Addresses| d.busy())
    });
    assert!(done.after, "the save is still on its way");
}

// The closest test is `a_save_outlives_the_page_it_was_sent_from` (`save_left_tests.rs`); it cannot be extended, because it saves the side
// panel of the Permissions tab.
#[test]
fn a_save_outlives_the_tab_and_the_page_it_was_sent_from() {
    for page_left in [false, true] {
        let run = |answer| {
            drive(vec![answer], |st| {
                let draft = Signal::new(Some(sent(&["the office"])));
                let typed = Signal::new(String::new());
                typed.manually_drop();
                if page_left {
                    draft.manually_drop();
                }
                async move {
                    save_now(st, draft, typed, sent(&["the office"])).await;
                    draft.try_peek().ok().and_then(|d| d.clone())
                }
            })
        };
        changed(&run(ok()));
        let done = run(refusal("ip_allow", "That is no network."));
        // Nobody sees the input, so the refusal is a message; a page that is still there keeps it for the tab too.
        assert_eq!(done.errors, ["Allowed addresses: That is no network."]);
        let kept = (!page_left).then(|| "That is no network.".to_string());
        assert_eq!(done.after.map(|d| d.error), kept);
    }
}

// The closest test is `tags_are_not_added_twice_in_any_case_and_the_limit_holds` (`tags_input/mod.rs`); it cannot be extended, because it
// knows no role, and this asks whether there is something to save.
#[test]
fn typed_text_counts_as_a_change() {
    let own = Role {
        ip_allow: list(&["203.0.113.0/24"]),
        ..role("r-1")
    };
    let typing = |text: &str| Addresses::of(&own, &None).with_typed(text);
    assert!(!typing("").changed(&own));
    assert!(!typing(" , ").changed(&own));
    assert!(
        !typing("203.0.113.0/24").changed(&own),
        "it is in the list already"
    );
    let now = typing("198.51.100.7");
    assert!(now.changed(&own));
    assert_eq!(now.list, list(&["203.0.113.0/24", "198.51.100.7"]));
}

// The closest test is `a_refused_entry_shows_the_servers_reason` above; it cannot be extended, because it follows a save, and this asks what
// a block says about the list it shows.
#[test]
fn the_help_and_the_marked_chips_follow_the_list() {
    assert_eq!(sent(&[]).help(), t!("access-addresses-help"));
    let good = ["203.0.113.0/24", "2001:db8::1"];
    assert_eq!(sent(&good).help(), t!("access-addresses-help-only"));
    let mixed = sent(&["203.0.113.0/24", "the office", "10.0.0.0/33"]);
    assert!(mixed.wrong().is_empty(), "nothing was refused yet");
    let refused = |a: Addresses| Addresses {
        error: "No.".into(),
        ..a
    };
    assert_eq!(refused(mixed).wrong(), ["the office", "10.0.0.0/33"]);
    // A list that would lock the person out has no wrong entry.
    assert!(refused(sent(&good)).wrong().is_empty());
}
