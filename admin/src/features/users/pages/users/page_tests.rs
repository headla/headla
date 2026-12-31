//! Tests of a person's page: how a new person starts and when the form is locked.

use super::*;

#[test]
fn a_new_user_starts_with_no_role_ticked_and_an_invite_only_when_mail_can_be_sent() {
    // The person who adds someone ticks the roles: nothing is given that was not chosen (issue #318).
    assert!(fresh(true).roles.is_empty() && fresh(false).roles.is_empty());
    assert!(fresh(true).invite && !fresh(false).invite);
}

// The closest test is `a_person_who_may_only_read_gets_no_create_save_or_delete` (`app/state/rights.rs`); it cannot be extended,
// because it knows no page: here the user page decides from those rights whether its form is locked and shows the notice (#729).
#[test]
fn a_person_without_insert_gets_a_locked_new_user_form_with_the_notice() {
    let no_insert = Rights {
        create: false,
        change: true,
        delete: true,
    };
    assert_eq!(
        lock(no_insert, false, false),
        (true, true),
        "a new person: locked, with the notice"
    );
    assert_eq!(
        lock(no_insert, true, false),
        (false, false),
        "a person who exists may be changed"
    );
    let only_read = Rights::default();
    assert_eq!(lock(only_read, true, false), (true, true));
    let deletes = Rights {
        delete: true,
        ..Rights::default()
    };
    assert_eq!(
        lock(deletes, true, false),
        (true, false),
        "a person who may delete is not told the page is read-only"
    );
    assert_eq!(
        lock(deletes, true, true),
        (true, true),
        "the page of an administrator offers them no delete either, so the notice is there (issue #1204)"
    );
    assert_eq!(
        lock(no_insert, true, true),
        (false, false),
        "who may change people still changes the names of an administrator"
    );
    let adds = Rights {
        create: true,
        ..Rights::default()
    };
    assert_eq!(lock(adds, false, false), (false, false));
}

// The closest test is `a_person_without_insert_gets_a_locked_new_user_form_with_the_notice` above; it is about the right to add, and this one
// about a list of fields on it and on the right to change (issue #1249), whose menu is drawn by `head.rs`.
#[test]
fn a_grant_limited_to_some_fields_offers_what_the_server_lets_it_do() {
    let all = Rights::from(|_| true);
    let status_only = Writes::only(&["id", "status"]);
    let menu =
        |writes: &Writes| head::menu_entries(all.whole_change(writes), true, true, &Account::Open);
    assert_eq!(
        menu(&Writes::default()),
        ["resend-invite", "unlock-account", "delete-user"]
    );
    assert_eq!(
        menu(&status_only),
        ["delete-user"],
        "the invite and the lock need the whole grant"
    );
    // A new person needs an address: a list without it leaves no form to use.
    let starts = |writes: &Writes| Start::of(writes, true).refusal().is_none();
    assert!(starts(&Writes::only(&["email", "id"])) && starts(&Writes::default()));
    assert!(!starts(&status_only));
}
