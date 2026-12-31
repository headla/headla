//! Which roles the signed-in person may give or take away on the page of a person (issue #1107). The rule is the one of `first_without_right` in
//! `crates/services/src/users/membership.rs`: an administrator every role; anyone else never the Administrator role, and another role
//! only when they hold it or may change roles. A role they may not move is shown disabled with the reason, so the 403 after Save
//! (issue #1092) is not the first they hear of it. Hiding is for clarity; the server still refuses. The same person gets one more
//! answer here (issue #1113): whether they may change the account of a person who holds an administrator role, the rule of
//! `check_account` in the same file of the server, and whether they may change what a person signs in with (issue #1193), the rule of
//! `check_sign_in` there. [`Account`] holds the answer for the page of one person. The roles of an administrator are part of a
//! closed account (issue #1155).

use crate::app::state::{AppState, Rights};
use crate::i18n::{isolate, t};
use dioxus::prelude::ReadableExt;
use headla_wire::access::Role;
use headla_wire::users::User;

/// What decides the rule for the signed-in person.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Giver {
    /// An administrator: every role.
    pub superuser: bool,
    /// May change roles (`headla:roles` update).
    pub manages_roles: bool,
    /// The ids of the roles they hold.
    pub held: Vec<String>,
}

impl Giver {
    /// The person signed in to `st`. While who they are is unread nothing is known, and an unknown is never called closed (#544): every
    /// role stays open and the server answers on Save.
    pub fn of(st: &AppState) -> Option<Giver> {
        let me = st.me.read();
        let me = me.as_ref()?;
        Some(Giver {
            superuser: me.superuser,
            manages_roles: Rights::of(st, "headla:roles").change,
            held: me.user.held().to_vec(),
        })
    }

    /// Why `role` is shown disabled; none when the person may give it or take it away.
    pub fn refusal(&self, role: &Role) -> Option<Reason> {
        if self.superuser {
            None
        } else if role.is_superuser {
            Some(Reason {
                id: format!("user-role-reason-{}", role.id),
                text: t!("users-roles-administrator-only", role = isolate(&role.name)),
            })
        } else if !self.manages_roles && !self.held.contains(&role.id) {
            Some(Reason {
                id: "user-role-reason-not-held".into(),
                text: t!("users-roles-not-held"),
            })
        } else {
            None
        }
    }

    /// Whether the person may change the account (email address, password, status, second factor, sessions, lock, invite, removal) of a
    /// person who holds the roles `held` (ids): an administrator may, anyone else only when none of `held` is an administrator role.
    pub fn changes_account(&self, held: &[String], roles: &[Role]) -> bool {
        self.superuser || !roles.iter().any(|r| r.is_superuser && held.contains(&r.id))
    }

    /// What the person may change of the account of one who holds the roles `held` (ids).
    fn account(&self, held: &[String], roles: &[Role]) -> Account {
        if !self.changes_account(held, roles) {
            return Account::Closed;
        }
        let of_id = |id: &String| roles.iter().find(|r| r.id == *id);
        match held
            .iter()
            .filter_map(of_id)
            .find(|r| self.refusal(r).is_some())
        {
            Some(role) => Account::SignInClosed(role.name.clone()),
            None => Account::Open,
        }
    }
}

/// What the signed-in person may change of the account whose page is open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Account {
    /// Everything.
    #[default]
    Open,
    /// Everything but what the person signs in with (email address, password, two-factor sign-in, invite): they hold a role the signed-in
    /// person has no right to, whose name this is (issue #1193).
    SignInClosed(String),
    /// Only the names: the account is an administrator's and the signed-in person is not one (issue #1113).
    Closed,
}

impl Account {
    /// The account of `user` (none for a new person), as the person signed in to `st` finds it. While who that is is unread it is open
    /// (#544); the server answers on Save. Who may not change people at all is told so by the page, not by a role.
    pub fn of(st: &AppState, user: Option<&User>, roles: &[Role]) -> Account {
        let (Some(user), Some(giver)) = (user, Giver::of(st)) else {
            return Account::Open;
        };
        match giver.account(user.held(), roles) {
            Account::SignInClosed(_) if !Rights::of(st, super::page::USERS).change => Account::Open,
            account => account,
        }
    }

    pub fn closed(&self) -> bool {
        *self == Account::Closed
    }

    /// The role that closes what the person signs in with though the rest of the account is open. Each control says in its own words
    /// that it needs this role or the right to edit roles.
    pub fn missing_role(&self) -> Option<&str> {
        match self {
            Account::SignInClosed(role) => Some(role),
            _ => None,
        }
    }

    /// May the viewer sign devices out? Their own sessions need no grant; another person's need the whole grant (`SessionService::allow`).
    pub fn signs_out(&self, own: bool, locked: bool, whole: bool) -> bool {
        own || (!locked && whole && !self.closed())
    }

    /// Whether the signed-in person can send an invite again from the menu of the page; `locked`: they may only read users.
    pub fn resends_invite(&self, locked: bool) -> bool {
        !locked && *self == Account::Open
    }
}

/// The people whose account the signed-in person may not change, for the list that offers no selection of them. While who is signed in
/// is unread nothing is closed (#544).
pub fn closed_accounts(giver: Option<&Giver>, people: &[User], roles: &[Role]) -> Vec<String> {
    let Some(giver) = giver else { return vec![] };
    people
        .iter()
        .filter(|u| !giver.changes_account(u.held(), roles))
        .map(|u| u.id.clone())
        .collect()
}

/// Why role boxes are disabled: the id the boxes point at (`aria-describedby`) and the words. Boxes closed for one reason share it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reason {
    pub id: String,
    pub text: String,
}

impl Reason {
    /// The one reason on the page of an administrator, whose roles only an administrator changes (issue #1155).
    pub fn of_administrator() -> Reason {
        Reason {
            id: "user-role-reason-account".into(),
            text: t!("users-roles-of-administrator"),
        }
    }
}

#[cfg(test)]
#[path = "role_rights_tests.rs"]
mod tests;
