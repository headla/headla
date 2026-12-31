//! The header of a person's page (issue #546): which entries its "more" menu has (send the invite again and lift the account lock need
//! `update` on users, delete needs `delete`) and which tabs it has (Activity only for a person who may read the activity log).

use super::actions;
use super::role_rights::Account;
use crate::app::state::{AppState, Rights};
use crate::components::MenuItem;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::users::User;

/// The test ids of the entries of the menu, in order: the invite again (until accepted), the lift of the lock (while locked), the delete.
/// None is offered for an account that is closed to the signed-in person (issue #1113).
pub fn menu_entries(
    r: Rights,
    invited: bool,
    locked: bool,
    account: &Account,
) -> Vec<&'static str> {
    [
        (
            "resend-invite",
            invited && account.resends_invite(!r.change),
        ),
        ("unlock-account", r.change && locked),
        ("delete-user", r.delete),
    ]
    .into_iter()
    .filter(|(_, on)| *on && !account.closed())
    .map(|(id, _)| id)
    .collect()
}

/// The page's "more" menu of `user` (none for a new one); the delete asks first (`confirm`) and is red. The invite is a way into the
/// account: when a role of the person closes that, it is no entry here but a closed button with the reason on the profile (issue #1193).
pub fn menu(
    st: AppState,
    r: Rights,
    (user, account): (Option<&User>, &Account),
    confirm: Signal<Option<String>>,
) -> Vec<MenuItem> {
    let Some(u) = user else { return vec![] };
    let (id, invited, locked) = (
        u.id.clone(),
        u.state() == "invited",
        u.locked_until.is_some(),
    );
    let mut confirm = confirm;
    menu_entries(r, invited, locked, account)
        .into_iter()
        .map(|entry| {
            let id = id.clone();
            match entry {
                "resend-invite" => MenuItem::new(
                    &t!("users-users-send-invite-again"),
                    entry,
                    EventHandler::new(move |_| actions::resend_invite(st, id.clone())),
                ),
                "unlock-account" => MenuItem::new(
                    &t!("users-users-unlock-account"),
                    entry,
                    EventHandler::new(move |_| actions::unlock(st, id.clone())),
                ),
                _ => MenuItem::new(
                    &t!("users-users-delete-user"),
                    entry,
                    EventHandler::new(move |_| confirm.set(Some(id.clone()))),
                )
                .danger(),
            }
        })
        .collect()
}

/// The keys of the tabs of a person who exists: Roles for one who may read those of the person and roles at all (issue #1759; also the
/// group of roles in the form of a new person), Sessions for one who may read every field of people
/// (issue #1142; the server refuses anyone else), Activity for one who may read the activity log.
pub fn tab_keys(roles: bool, sessions: bool, activity: bool) -> Vec<&'static str> {
    [
        ("profile", true),
        ("roles", roles),
        ("sessions", sessions),
        ("activity", activity),
    ]
    .into_iter()
    .filter(|(_, on)| *on)
    .map(|(key, _)| key)
    .collect()
}

/// The tabs of an existing user (a new one has a single form) by their keys ([`tab_keys`]), with their names.
pub fn tabs(keys: Vec<&'static str>) -> Vec<(String, String)> {
    keys.into_iter()
        .map(|k| {
            let label = match k {
                "profile" => t!("users-users-profile"),
                "roles" => t!("common-roles"),
                "sessions" => t!("users-users-sessions"),
                _ => t!("common-activity"),
            };
            (k.to_string(), label)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `a_new_user_starts_with_no_role_ticked_and_an_invite_only_when_mail_can_be_sent` (`page.rs`); it cannot be
    // extended, because it is about the draft of a new person, not the header of one who exists.
    #[test]
    fn the_menu_of_a_person_offers_only_what_the_signed_in_person_may_do() {
        let all = Rights {
            create: true,
            change: true,
            delete: true,
        };
        assert_eq!(
            menu_entries(all, true, true, &Account::Open),
            ["resend-invite", "unlock-account", "delete-user"]
        );
        assert_eq!(
            menu_entries(all, false, false, &Account::Open),
            ["delete-user"]
        );
        assert!(
            menu_entries(
                Rights {
                    create: true,
                    ..Rights::default()
                },
                true,
                true,
                &Account::Open
            )
            .is_empty(),
            "a reader gets no menu"
        );
        let change = Rights {
            change: true,
            ..Rights::default()
        };
        assert_eq!(
            menu_entries(change, true, true, &Account::Open),
            ["resend-invite", "unlock-account"]
        );
        let delete = Rights {
            delete: true,
            ..Rights::default()
        };
        assert_eq!(
            menu_entries(delete, true, true, &Account::Open),
            ["delete-user"]
        );
        // The account of an administrator, seen by one who is not (issue #1113): no entry, whatever the rights.
        assert!(menu_entries(all, true, true, &Account::Closed).is_empty());
        // A role of the person closes what they sign in with (issue #1193): the invite stands closed on the page, not in the menu.
        assert_eq!(
            menu_entries(all, true, true, &Account::SignInClosed("Editor".into())),
            ["unlock-account", "delete-user"]
        );
    }

    #[test]
    fn the_activity_tab_is_there_only_for_a_person_who_may_read_the_log() {
        let all = tab_keys(true, true, true);
        assert_eq!(all, ["profile", "roles", "sessions", "activity"]);
        assert_eq!(
            tab_keys(true, true, false),
            ["profile", "roles", "sessions"]
        );
        // Issue #1142: a grant limited to some fields reaches no sessions, and the roles only when it names them.
        assert_eq!(tab_keys(true, false, false), ["profile", "roles"]);
        assert_eq!(tab_keys(false, false, true), ["profile", "activity"]);
    }
}
