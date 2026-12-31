//! The draft of a role's Details tab (issues #508, #419): its name, description and key while they are edited, what a save sends, and
//! where a refused key is said. The key is the word a script finds the role by; the built-in roles and the Administrator role keep theirs.

use super::base::base_shown;
use crate::api::Refused;
use crate::i18n::t;
use headla_core::access::{ANON_ROLE, AUTHENTICATED_ROLE};
use headla_wire::access::{Role, RoleChange};

/// The name, description and key being edited on the Details tab of the role `id`, and the server's message about the key.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Details {
    pub id: String,
    pub name: String,
    pub description: String,
    pub key: String,
    pub key_error: String,
    /// "May use the admin" (issue #1252).
    pub admin_access: bool,
    /// The id of the role this role is based on (issue #1367); empty: none. `base_error` is the server's message about it.
    pub based_on: String,
    pub base_error: String,
}

impl Details {
    /// What the tab of `role` shows: the draft when it is this role's, else the role's own values.
    pub fn of(role: &Role, draft: &Option<Details>) -> Details {
        match draft {
            Some(d) if d.id == role.id => d.clone(),
            _ => Details {
                id: role.id.clone(),
                name: role.name.clone(),
                description: role.description.clone(),
                key: role.key.clone().unwrap_or_default(),
                key_error: String::new(),
                admin_access: role.admin_access,
                based_on: role.based_on.clone().unwrap_or_default(),
                base_error: String::new(),
            },
        }
    }

    /// The change a save sends: the name and the description, and the key only when it differs from the role's (an empty box
    /// removes it).
    pub fn change(&self, role: &Role) -> RoleChange {
        let key = self.key.trim();
        let changed = key != role.key.as_deref().unwrap_or_default();
        // A built-in role keeps its name, description and key: only its switch can change.
        let own = !role.built_in;
        // Only a role people made has a base; an empty choice clears it.
        let base_changed =
            base_shown(role) && self.based_on != role.based_on.clone().unwrap_or_default();
        RoleChange {
            based_on: base_changed.then(|| Some(self.based_on.clone()).filter(|b| !b.is_empty())),
            name: own.then(|| self.name.trim().to_string()),
            description: own.then(|| self.description.trim().to_string()),
            key: (own && changed).then(|| key.to_string()),
            admin_access: (self.admin_access != role.admin_access).then_some(self.admin_access),
            ..RoleChange::default()
        }
    }
}

/// The server's message about the key, when the refusal `r` names it.
pub fn key_problem(r: &Refused) -> Option<String> {
    r.fields
        .iter()
        .find(|f| f.field == "key")
        .map(|f| f.message.clone())
}

/// The server's message about the base, when the refusal `r` names it (a loop, a role that cannot be a base).
pub fn base_problem(r: &Refused) -> Option<String> {
    r.fields
        .iter()
        .find(|f| f.field == "based_on")
        .map(|f| f.message.clone())
}

/// Like `settled`, for the message about the base: kept only while the draft still holds the base that was sent.
pub fn settled_base(
    current: Option<Details>,
    sent: &Details,
    base_error: String,
) -> Option<Details> {
    match current {
        Some(mut d) if d.id == sent.id && d.based_on == sent.based_on => {
            d.base_error = base_error;
            Some(d)
        }
        other => other,
    }
}

/// The draft once the save of `sent` comes back: only the key's message changes (`key_error`, empty when the save went through), and
/// only while the draft still holds the role and the key that were sent. What was typed while the save ran stays.
pub fn settled(current: Option<Details>, sent: &Details, key_error: String) -> Option<Details> {
    match current {
        Some(mut d) if d.id == sent.id && d.key == sent.key => {
            d.key_error = key_error;
            Some(d)
        }
        other => other,
    }
}

/// A role whose key can change: one people made (not a built-in role, not the Administrator role).
pub fn key_editable(role: &Role) -> bool {
    !role.built_in && !role.is_superuser
}

/// Does "May use the admin" mean anything for this role? Not for the Administrator role, which always may, and not for the anonymous
/// role: a visitor who is not signed in never uses the admin (issue #1334).
pub fn panel_switch_shown(role: &Role) -> bool {
    !role.is_superuser && role.id != ANON_ROLE
}

/// Can the person set "May use the admin" on this page? Not a reader, and not for the Administrator role. Of the built-in roles only
/// the signed-in one can be set: its value decides for every person with no role of their own.
pub fn panel_switch_editable(role: &Role, locked: bool) -> bool {
    !locked && panel_switch_shown(role) && (!role.built_in || role.id == AUTHENTICATED_ROLE)
}

/// The note above the details of a built-in role: that nothing can be changed, or what stays fixed beside the switch.
pub fn built_in_note(role: &Role, locked: bool) -> String {
    if panel_switch_editable(role, locked) {
        t!("access-details-built-in-switch")
    } else {
        t!("access-details-built-in")
    }
}

#[cfg(test)]
#[path = "details_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "details_switch_tests.rs"]
mod switch_tests;
