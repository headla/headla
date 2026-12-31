//! Tests of `role_rights.rs`: which roles and which accounts a person who is not an administrator may change.

// New: no test of this file exists; the closest, `the_first_choice_names_the_zone_it_stands_for` in the account's `time_zone.rs`,
// names the choices of a select, not which roles a person may give.
use super::*;

fn role(id: &str, superuser: bool) -> Role {
    Role {
        id: id.into(),
        is_superuser: superuser,
        ..Role::default()
    }
}

fn manager(manages_roles: bool) -> Giver {
    Giver {
        superuser: false,
        manages_roles,
        held: vec!["manager".into()],
    }
}

#[test]
fn an_administrator_may_give_every_role() {
    let admin = Giver {
        superuser: true,
        ..Giver::default()
    };
    assert_eq!(admin.refusal(&role("admin", true)), None);
    assert_eq!(admin.refusal(&role("editor", false)), None);
}

#[test]
fn a_user_manager_may_not_give_the_administrator_role_and_may_give_a_role_they_hold() {
    let m = manager(false);
    let mut administrator = role("admin", true);
    administrator.name = "Administrator".into();
    assert_eq!(
        m.refusal(&administrator).map(|r| r.text).as_deref(),
        Some("Only an administrator can give the Administrator role or take it away.")
    );
    assert_eq!(m.refusal(&role("manager", false)), None);
    assert_eq!(
        m.refusal(&role("editor", false)).map(|r| r.text).as_deref(),
        Some(
            "You can only give or take away roles you hold yourself, unless you may change roles."
        )
    );
}

#[test]
fn who_may_change_roles_gives_every_role_but_administrator() {
    let m = manager(true);
    assert_eq!(m.refusal(&role("editor", false)), None);
    assert!(
        m.refusal(&role("admin", true)).is_some(),
        "an administrator role stays the administrators' own"
    );
}

fn person(id: &str, role: Option<&str>) -> User {
    User {
        id: id.into(),
        roles: Some(role.map(String::from).into_iter().collect()),
        ..User::default()
    }
}

#[test]
fn only_an_administrator_changes_the_account_of_one_who_holds_an_administrator_role() {
    let roles = [role("admin", true), role("editor", false)];
    let admin = Giver {
        superuser: true,
        ..Giver::default()
    };
    let m = manager(true);
    let (holds_admin, holds_editor) = (
        vec!["editor".to_string(), "admin".to_string()],
        vec!["editor".to_string()],
    );
    assert!(admin.changes_account(&holds_admin, &roles));
    assert!(
        !m.changes_account(&holds_admin, &roles),
        "any administrator role closes it"
    );
    assert!(m.changes_account(&holds_editor, &roles));
    assert!(m.changes_account(&[], &roles), "a person with no role");
    assert!(
        m.changes_account(&["gone".to_string()], &roles),
        "an id that is no role holds nothing"
    );
}

/// Issue #1193. The closest test is the one above: it knows only whether the whole account is closed, and its editor is open to a
/// manager who may change roles; here the roles of the person close a part of it, with a reason that names one.
#[test]
fn what_a_person_signs_in_with_is_closed_to_who_has_no_right_to_one_of_their_roles() {
    let named = |id: &str, name: &str| Role {
        name: name.into(),
        ..role(id, id == "admin")
    };
    let roles = [
        named("admin", "Administrator"),
        named("author", "Author"),
        named("editor", "Editor"),
        named("manager", "Manager"),
    ];
    let of = |who: &Giver, held: &[&str]| {
        let held: Vec<String> = held.iter().map(|r| r.to_string()).collect();
        who.account(&held, &roles)
    };
    let m = manager(false);
    assert_eq!(
        of(&m, &["manager", "editor", "author"]).missing_role(),
        Some("Editor"),
        "the first of their roles without the right, as the server names it"
    );
    assert_eq!(of(&m, &["manager"]), Account::Open, "a role they hold");
    assert_eq!(of(&m, &[]), Account::Open, "a person with no role");
    assert_eq!(of(&manager(true), &["editor"]), Account::Open);
    for who in [m, manager(true)] {
        let account = of(&who, &["editor", "admin"]);
        assert!(account.closed(), "an administrator's is closed as a whole");
        assert_eq!(account.missing_role(), None);
        assert!(!account.resends_invite(false));
    }
    let admin = Giver {
        superuser: true,
        ..Giver::default()
    };
    assert_eq!(of(&admin, &["editor", "admin"]), Account::Open);
    assert!(Account::Open.resends_invite(false));
    assert!(
        !Account::Open.resends_invite(true),
        "who may only read users has no menu"
    );
    assert!(!of(&manager(false), &["editor"]).resends_invite(false));
}

#[test]
fn the_list_closes_the_administrators_for_a_user_manager_and_nothing_for_an_unknown_viewer() {
    let roles = [role("admin", true), role("editor", false)];
    let people = [
        person("a", Some("admin")),
        person("e", Some("editor")),
        person("n", None),
    ];
    assert_eq!(
        closed_accounts(Some(&manager(false)), &people, &roles),
        ["a"]
    );
    let admin = Giver {
        superuser: true,
        ..Giver::default()
    };
    assert!(closed_accounts(Some(&admin), &people, &roles).is_empty());
    assert!(closed_accounts(None, &people, &roles).is_empty());
}

// Closest test: the one above (`closed_accounts`) is about who may be changed; this is about signing devices out.
#[test]
fn a_person_signs_their_own_devices_out_without_the_grant_but_not_another_persons() {
    let open = Account::Open;
    // Own sessions need no grant, even a locked form or a limited list.
    assert!(open.signs_out(true, true, false));
    assert!(!open.signs_out(false, false, false));
    assert!(open.signs_out(false, false, true));
    assert!(!open.signs_out(false, true, true));
}
