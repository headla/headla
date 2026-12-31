//! The menu of the header of one role's page (issue #546): Rename for a person who may change roles, Delete role for one who may delete
//! them (never for a built-in role). A person who may only read roles gets no menu at all.

use crate::app::state::Rights;
use crate::components::MenuItem;
use crate::i18n::t;
use dioxus::prelude::*;

/// The test ids of the entries of the menu, in order.
pub fn menu_entries(r: Rights, built_in: bool) -> Vec<&'static str> {
    let mut out = vec![];
    if r.change {
        out.push("role-rename");
    }
    if r.delete && !built_in {
        out.push("role-delete-header");
    }
    out
}

/// The menu: Rename opens the Details tab, Delete role asks first (`confirm`). Delete is red.
pub fn menu(
    r: Rights,
    built_in: bool,
    tab: Signal<String>,
    confirm: Signal<bool>,
) -> Vec<MenuItem> {
    let mut tab = tab;
    menu_entries(r, built_in)
        .into_iter()
        .map(|id| match id {
            "role-rename" => MenuItem::new(
                &t!("access-roles-rename"),
                id,
                EventHandler::new(move |_| tab.set("details".into())),
            ),
            _ => MenuItem::asks_to_delete(&t!("access-roles-delete-role"), id, confirm),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `a_person_who_may_only_read_gets_no_create_save_or_delete` (`app/state/rights.rs`); it cannot be extended, because
    // it does not know which entries the menu of a role has.
    #[test]
    fn the_menu_of_a_role_offers_only_what_the_person_may_do() {
        let all = Rights::from(|_| true);
        assert_eq!(
            menu_entries(all, false),
            ["role-rename", "role-delete-header"]
        );
        assert_eq!(
            menu_entries(all, true),
            ["role-rename"],
            "a built-in role is never deleted"
        );
        assert!(
            menu_entries(Rights::default(), false).is_empty(),
            "a reader gets no menu"
        );
        let change = Rights {
            change: true,
            ..Rights::default()
        };
        assert_eq!(menu_entries(change, false), ["role-rename"]);
        let delete = Rights {
            delete: true,
            ..Rights::default()
        };
        assert_eq!(menu_entries(delete, false), ["role-delete-header"]);
    }
}
