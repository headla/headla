//! The roles of a person as checkboxes, in sets: first the boxes the signed-in person may change, then those that are disabled, each set
//! with its reason right under it, so a reason is written once and stands with the boxes it explains (issue #1155). Who may change what
//! is decided in `role_rights.rs`.

use super::form::edit;
use super::invite_summary::InviteSummary;
use super::limited::LimitedNote;
use super::role_rights::{Giver, Reason};
use super::UserDraft;
use crate::app::state::{AppState, Writes};
use crate::components::{icons, Checkbox};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::access::Role;

/// Role boxes that stand together: open ones, or ones that are disabled for one reason.
#[derive(Clone, Debug, PartialEq, Eq)]
struct RoleSet {
    /// The id and the name of each role, in the order of the roles list.
    roles: Vec<(String, String)>,
    /// Why the boxes are disabled; none for open ones.
    reason: Option<Reason>,
}

/// The boxes of `roles` that `giver` finds on the page of a person who holds the roles `stored` (none for a new person): the open ones
/// first, then a set per reason. A built-in role is given automatically and has no box. A `locked` form is disabled as a whole and the
/// notice above it says why, so it gets no reasons.
fn role_sets(
    giver: Option<&Giver>,
    locked: bool,
    stored: &[String],
    roles: &[Role],
) -> Vec<RoleSet> {
    let giver = giver.filter(|_| !locked);
    // The server refuses any change of the roles of an administrator (`check_account`), also of a role `giver` holds.
    let account = giver.is_some_and(|g| !g.changes_account(stored, roles));
    let mut open = vec![];
    let mut shut: Vec<RoleSet> = vec![];
    for role in roles.iter().filter(|r| !r.built_in) {
        let named = (role.id.clone(), role.name.clone());
        let reason = if account {
            Some(Reason::of_administrator())
        } else {
            giver.and_then(|g| g.refusal(role))
        };
        if reason.is_none() {
            open.push(named);
        } else if let Some(set) = shut.iter_mut().find(|s| s.reason == reason) {
            set.roles.push(named);
        } else {
            shut.push(RoleSet {
                roles: vec![named],
                reason,
            });
        }
    }
    if !open.is_empty() {
        shut.insert(
            0,
            RoleSet {
                roles: open,
                reason: None,
            },
        );
    }
    shut
}

/// The roles in the form of a person: locked when `writes` leaves them out, with the note that says why (issue #1480); the form of a new person
/// then has no roles at all. A `locked` form has the notice of the page.
#[component]
pub fn RolesPart(
    draft: Signal<Option<UserDraft>>,
    roles: Vec<Role>,
    locked: bool,
    writes: Writes,
    #[props(default)] refused: bool,
) -> Element {
    let shut = !writes.field("roles");
    rsx! {
        div { class: "stack",
            if shut && !locked { LimitedNote {} }
            fieldset { class: "read-only-form", disabled: shut,
                RolePicker { draft, roles, locked: locked || shut, refused }
            }
        }
    }
}

/// The roles a user holds, as checkboxes, with what an invitation gives under them (issue #341: the hint is part of the Roles group).
#[component]
pub fn RolePicker(
    draft: Signal<Option<UserDraft>>,
    roles: Vec<Role>,
    /// The person may only read users: the notice over the form says why every box is disabled, so no role gets a reason (issue #1155).
    #[props(default)]
    locked: bool,
    /// The roles are what a refused save names: the last active administrator (issue #508).
    #[props(default)]
    refused: bool,
) -> Element {
    let stored = draft().and_then(|d| d.stored);
    let stored = stored.map(|u| u.held().to_vec()).unwrap_or_default();
    // A role the signed-in person may not give or take away is disabled, with the reason under its box (issue #1107).
    let giver = Giver::of(&use_context::<AppState>());
    let sets = role_sets(giver.as_ref(), locked, &stored, &roles);
    rsx! {
        div { class: "field",
            div { class: "label", id: "user-roles-label", {t!("common-roles")} }
            div { class: "role-sets", role: "group", "aria-labelledby": "user-roles-label", "data-testid": "user-roles",
                for set in sets {
                    RoleSetBoxes { key: "{set.reason.as_ref().map_or(\"open\", |r| r.id.as_str())}", draft, set }
                }
            }
            div { class: "description", {t!("users-users-everyone-signed-in-also-has")} }
            if refused { div { class: "error-text", "data-testid": "user-roles-error", {t!("users-last-admin-role-field")} } }
            // It asks for a role, which nobody can tick in a locked form (issue #1480).
            if !locked { InviteSummary { draft, roles: roles.clone() } }
        }
    }
}

/// The boxes of one set in a row (a list on a phone), and the reason they are disabled for under them, with a lock.
#[component]
fn RoleSetBoxes(draft: Signal<Option<UserDraft>>, set: RoleSet) -> Element {
    let held = draft().map(|d| d.roles).unwrap_or_default();
    let RoleSet { roles, reason } = set;
    let why = reason.as_ref().map(|r| r.id.clone()).unwrap_or_default();
    rsx! {
        div { class: "role-set",
            div { class: "row role-options",
                for (rid, rname) in roles {
                    Checkbox {
                        key: "{rid}",
                        label: rname,
                        checked: held.contains(&rid),
                        testid: format!("user-role-{rid}"),
                        disabled: reason.is_some(),
                        describedby: why.clone(),
                        onchange: move |on: bool| {
                            let rid = rid.clone();
                            edit(draft, |x| {
                                x.roles.retain(|r| *r != rid);
                                if on { x.roles.push(rid); }
                            });
                        },
                    }
                }
            }
            if let Some(reason) = reason {
                div { class: "role-reason", id: "{reason.id}", "data-testid": "{reason.id}",
                    {icons::icon("lock", 14)}
                    span { "{reason.text}" }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    // The closest tests are those of `role_rights.rs`, which ask about one role; these ask what the whole picker closes and says.
    use super::*;

    /// The roles of the page: Administrator, Author, Manager, Editor and the built-in one that is never offered.
    fn listed() -> Vec<Role> {
        ["admin", "author", "manager", "editor", "signed-in"]
            .into_iter()
            .map(|id| Role {
                id: id.into(),
                name: id.to_uppercase(),
                is_superuser: id == "admin",
                built_in: id == "signed-in",
                ..Role::default()
            })
            .collect()
    }

    fn manager(manages_roles: bool) -> Giver {
        Giver {
            superuser: false,
            manages_roles,
            held: vec!["manager".into()],
        }
    }

    /// Each set as the names of its roles, the id of its reason and the words.
    fn read(sets: &[RoleSet]) -> Vec<(String, &str, &str)> {
        sets.iter()
            .map(|s| {
                let names: Vec<_> = s.roles.iter().map(|(_, name)| name.as_str()).collect();
                let (id, text) = s
                    .reason
                    .as_ref()
                    .map_or(("", ""), |r| (r.id.as_str(), r.text.as_str()));
                (names.join(" "), id, text)
            })
            .collect()
    }

    #[test]
    fn the_open_roles_come_first_and_the_closed_ones_stand_with_their_reason() {
        let sets = role_sets(Some(&manager(false)), false, &["editor".into()], &listed());
        assert_eq!(
            read(&sets),
            [
                ("MANAGER".into(), "", ""),
                (
                    "ADMIN".into(),
                    "user-role-reason-admin",
                    "Only an administrator can give the ADMIN role or take it away."
                ),
                (
                    "AUTHOR EDITOR".into(),
                    "user-role-reason-not-held",
                    "You can only give or take away roles you hold yourself, unless you may change roles."
                ),
            ]
        );
        assert_eq!(
            sets[0].roles,
            [("manager".to_string(), "MANAGER".to_string())]
        );
    }

    #[test]
    fn every_role_of_an_administrator_is_closed_to_anyone_else_with_one_reason() {
        let stored = ["manager".to_string(), "admin".to_string()];
        for manages_roles in [false, true] {
            let sets = role_sets(Some(&manager(manages_roles)), false, &stored, &listed());
            assert_eq!(
                read(&sets),
                [(
                    "ADMIN AUTHOR MANAGER EDITOR".into(),
                    "user-role-reason-account",
                    "Only an administrator can change the roles of an administrator."
                )]
            );
        }
    }

    #[test]
    fn an_administrator_a_locked_form_and_an_unknown_person_get_one_set_with_no_reason() {
        let admin = Giver {
            superuser: true,
            ..Giver::default()
        };
        let m = manager(false);
        for stored in [vec![], vec!["admin".to_string()]] {
            for (giver, locked) in [(Some(&admin), false), (Some(&m), true), (None, false)] {
                let sets = role_sets(giver, locked, &stored, &listed());
                assert_eq!(
                    read(&sets),
                    [("ADMIN AUTHOR MANAGER EDITOR".into(), "", "")]
                );
            }
        }
    }

    #[test]
    fn no_role_to_offer_is_no_set() {
        assert_eq!(role_sets(Some(&manager(false)), false, &[], &[]), []);
    }
}
