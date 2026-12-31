//! How the signed-in person can add somebody (issue #1480): the "New user" button of the list and the form of a new person ask the same
//! question, so the button never leads to a form that no save gets through. A new person needs an address and a way in: a password, or an
//! invite, which needs email to be set up. The server asks the list of the grant for both (`services/src/users/fields.rs`).

use super::page::USERS;
use super::UserDraft;
use crate::app::state::{AppState, Rights, Writes};
use crate::i18n::t;
use dioxus::prelude::ReadableExt;

/// A new user starts with no role (a box is ticked by the person who adds them), invited by email when email can be sent.
pub fn fresh(mail_ready: bool) -> UserDraft {
    UserDraft {
        roles: vec![],
        status: "active".into(),
        invite: mail_ready,
        ..Default::default()
    }
}

/// What the fields a person may write let them do with a new person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// Add one, with a password or an invite.
    Open,
    /// Add one with an invite only: the list has no password.
    InviteOnly,
    /// Nothing: the list has no address.
    NoAddress,
    /// Nothing: the list has no password, and no invite can be sent.
    NoWayIn,
}

impl Start {
    /// For one who may write `writes` of a new person; `mail_ready`: an invite can be sent.
    pub fn of(writes: &Writes, mail_ready: bool) -> Start {
        if !writes.field("email") {
            Start::NoAddress
        } else if writes.password() {
            Start::Open
        } else if mail_ready {
            Start::InviteOnly
        } else {
            Start::NoWayIn
        }
    }

    /// For the person signed in to `st`. While it is unread whether email is set up, nothing is called closed (#544).
    pub fn offered(st: &AppState) -> Start {
        let mail_ready = st.me.read().as_ref().is_none_or(|m| m.mail_ready);
        Start::of(&Rights::adds(st, USERS), mail_ready)
    }

    /// Why nobody can be added; none when somebody can.
    pub fn refusal(self) -> Option<String> {
        match self {
            Start::Open | Start::InviteOnly => None,
            Start::NoAddress => Some(t!("users-users-new-needs-address")),
            Start::NoWayIn => Some(t!("users-users-new-needs-way-in")),
        }
    }

    /// Is the invite of a new person the only way in, so its ticked box stays ticked?
    pub fn keeps_invite(self, invite: bool) -> bool {
        self == Start::InviteOnly && invite
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: `a_grant_limited_to_some_fields_offers_what_the_server_lets_it_do` (`page_tests.rs`), about the header of a person who
    // exists; this one is about a new person, whom the server also refuses without a password or an invite (issue #1480).
    #[test]
    fn a_new_person_needs_an_address_and_a_password_or_an_invite() {
        let of = |fields: &[&str], mail: bool| Start::of(&Writes::only(fields), mail);
        for mail in [true, false] {
            assert_eq!(Start::of(&Writes::default(), mail), Start::Open);
            assert_eq!(of(&["email", "password"], mail), Start::Open);
            assert_eq!(of(&["password", "status"], mail), Start::NoAddress);
        }
        assert_eq!(of(&["email", "id"], true), Start::InviteOnly);
        assert_eq!(of(&["email", "id"], false), Start::NoWayIn);

        assert_eq!(Start::Open.refusal(), None);
        assert_eq!(Start::InviteOnly.refusal(), None);
        assert_eq!(
            Start::NoAddress.refusal().as_deref(),
            Some("A new user needs an email address, and your role does not let you set it.")
        );
        assert_eq!(
            Start::NoWayIn.refusal().as_deref(),
            Some("A new user needs a password or an invite. Your role does not let you set a password, and invites cannot be sent until email is set up.")
        );
    }

    #[test]
    fn the_invite_stays_ticked_only_when_it_is_the_one_way_in() {
        assert!(Start::InviteOnly.keeps_invite(true));
        assert!(!Start::InviteOnly.keeps_invite(false), "it can be ticked");
        assert!(!Start::Open.keeps_invite(true));
    }
}
