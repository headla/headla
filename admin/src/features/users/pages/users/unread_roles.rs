//! What the pages of people show while the roles cannot be read though the signed-in person may read them (issue #1802): their heading, what
//! went wrong and a button that reads again. The list then leaves out what depends on the roles; no form opens, because a new person could
//! be saved without a role unnoticed, and the account of an administrator would look like one that may be changed. A form that is open
//! already stays with the roles read last, so nothing typed in it is lost.

use super::rows::display_name;
use crate::app::state::Reads;
use crate::components::{Alert, Breadcrumbs, Crumb, PageHead};
use crate::features::users;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::users::User;

/// What the list shows of people and whether they can be selected for the bulk delete, when the roles were read or not (`unread`): nobody
/// can tell who is an administrator then, so nobody is selected.
pub fn listed(reads: Reads, deletes: bool, unread: bool) -> (Reads, bool) {
    if unread {
        (reads.without("roles"), false)
    } else {
        (reads, deletes)
    }
}

/// The roles a page goes on with after a read of them, and why that read failed: the ones it `held` before stay when it did.
pub fn last_read(
    held: Option<Vec<Role>>,
    read: Result<Vec<Role>, String>,
) -> (Option<Vec<Role>>, Option<String>) {
    match read {
        Ok(roles) => (Some(roles), None),
        Err(said) => (held, Some(said)),
    }
}

/// The error: why the roles could not be read (`said`), what that means for this page (`means`) and the button that reads again.
#[component]
pub fn UnreadRoles(said: String, means: String, again: EventHandler<()>) -> Element {
    rsx! {
        div { style: "margin-bottom:1rem",
            Alert { color: "red", icon: "circle-exclamation-point", title: t!("users-roles-unread"), role: "alert".to_string(), testid: "error-alert",
                div { "{said}" }
                div { "{means}" }
                div { class: "alert-actions",
                    button { class: "btn btn-default", r#type: "button", "data-testid": "roles-unread-retry",
                        onclick: move |_| again.call(()), {t!("components-not-found-try-again")} }
                }
            }
        }
    }
}

/// The page of `user` (none for a new person) in place of its form.
#[component]
pub fn PersonWithoutRoles(user: Option<User>, said: String, again: EventHandler<()>) -> Element {
    let (name, about, means) = match &user {
        Some(u) => (
            display_name(u),
            u.address().to_string(),
            t!("users-roles-unread-person"),
        ),
        None => (
            t!("common-new-user"),
            t!("users-users-new-about"),
            t!("users-roles-unread-new"),
        ),
    };
    rsx! {
        Breadcrumbs { crumbs: vec![Crumb::to(&t!("common-users"), Route::Users(users::Route::List)), Crumb::here(&name)] }
        PageHead { icon: "user-cog", title: name, subtitle: about }
        UnreadRoles { said, means, again }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `only_an_administrator_changes_the_account_of_one_who_holds_an_administrator_role` (`role_rights_tests.rs`);
    // it cannot be extended, because it is about people whose roles were read (issue #1802).
    #[test]
    fn while_the_roles_are_unread_the_list_shows_none_and_selects_nobody() {
        let (reads, selects) = listed(Reads::default(), true, true);
        assert!(!reads.field("roles") && reads.field("email") && !selects);
        let (reads, selects) = listed(Reads::default(), true, false);
        assert!(reads.field("roles") && selects);
        assert!(!listed(Reads::default(), false, false).1);
    }

    // The closest test is the one above; it cannot be extended, because it is about the list, and this one about a form that is open.
    #[test]
    fn a_failed_read_keeps_the_roles_read_before_and_a_later_one_replaces_them() {
        let called = |name: &str| {
            vec![Role {
                name: name.into(),
                ..Role::default()
            }]
        };
        let busy = || Err("busy".to_string());
        assert_eq!(last_read(None, busy()), (None, Some("busy".into())));
        let old = Some(called("Editor"));
        assert_eq!(
            last_read(old.clone(), busy()),
            (old.clone(), Some("busy".into()))
        );
        let new = called("Author");
        assert_eq!(last_read(old, Ok(new.clone())), (Some(new), None));
    }
}
