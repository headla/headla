//! What an invitation gives (issue #318): before it is sent, the page says which roles the person will have, by their names, in the order of the
//! roles list, so the person who sends it sees what the boxes of the Roles tab came to. No role ticked is said too.

use super::UserDraft;
use crate::components::icons;
use crate::i18n::{isolate_each, t};
use dioxus::prelude::*;
use headla_wire::access::Role;

/// The names of the roles that are chosen, in the order of the roles list ("Author, Editor"); empty when none is.
pub fn roles_line(chosen: &[String], roles: &[Role]) -> String {
    let names: Vec<&str> = roles
        .iter()
        .filter(|r| chosen.contains(&r.id))
        .map(|r| r.name.as_str())
        .collect();
    isolate_each(&names)
}

/// The sentence under the buttons of a new invitation: the roles it gives, or that it gives none.
#[component]
pub fn InviteSummary(draft: Signal<Option<UserDraft>>, roles: Vec<Role>) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    if !d.invite || d.id.is_some() {
        return rsx! {};
    }
    let line = roles_line(&d.roles, &roles);
    rsx! {
        // No role chosen is a warning, not help text (issue #342).
        if line.is_empty() {
            p { class: "warn-note", role: "status", "data-testid": "invite-roles",
                {icons::icon("circle-exclamation-point", 16)}
                span { {t!("users-users-invite-gives-no-role")} }
            }
        } else {
            p { class: "description", role: "status", "data-testid": "invite-roles", style: "margin:0.5rem 0 0",
                {t!("users-users-invite-gives-roles", roles = line)}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, name: &str) -> Role {
        Role {
            id: id.into(),
            key: None,
            name: name.into(),
            ..Role::default()
        }
    }

    #[test]
    fn the_roles_chosen_are_named_in_the_order_of_the_list_and_none_chosen_is_empty() {
        let all = vec![
            role("author", "Author"),
            role("editor", "Editor"),
            role("writer", "Writer"),
        ];
        assert_eq!(roles_line(&["writer".into()], &all), "Writer");
        assert_eq!(
            roles_line(&["writer".into(), "author".into()], &all),
            "Author, Writer"
        );
        assert_eq!(roles_line(&[], &all), "");
        assert_eq!(
            roles_line(&["gone".into()], &all),
            "",
            "a role that does not exist is not named"
        );
    }
}
