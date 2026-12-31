//! The users table with its bulk delete. A click (or Enter) opens the person's page and closes the right panel; the preview button at the end of
//! the row (or Space) opens the quick look in the panel (issue #252).

use super::role_rights::{closed_accounts, Giver};
use super::{actions, rows};
use crate::app::state::{AppState, Reads};
use crate::components::data_table::{BulkAction, Column, DataTable, Table};
use crate::components::{words_match, Confirm, ListSearch};
use crate::features::users;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::users::User;

/// The sort the server is asked for: every column but Role, whose names the server does not hold (it keeps the ids of the roles). A sort
/// kept from before by a field the person may no longer read is dropped, since the server refuses it (issue #1142).
pub fn server_sort(sort: Option<String>, reads: &Reads) -> Option<String> {
    sort.filter(|s| {
        let key = s.trim_start_matches('-');
        key != "roles" && reads.field(key)
    })
}

/// Order `users` by the names of their roles when `sort` is the Role column (`roles`, or `-roles` for the other way), in the words the
/// list shows; any other sort, and one kept from before by roles that are not shown (`reads`), keeps the server's order.
pub fn order_by_roles(users: &mut [User], roles: &[Role], sort: Option<&str>, reads: &Reads) {
    let descending = match sort.filter(|_| reads.field("roles")) {
        Some("roles") => false,
        Some("-roles") => true,
        _ => return,
    };
    users.sort_by_cached_key(|u| rows::roles_key(u, roles));
    if descending {
        users.reverse();
    }
}

#[component]
pub fn UsersList(
    table: Table,
    columns: Vec<Column>,
    users: Vec<User>,
    roles: Vec<Role>,
    reads: Reads,
    loading: bool,
    deletes: bool,
) -> Element {
    let st = use_context::<AppState>();
    let mut bulk_ids = use_signal(Vec::<String>::new);
    let search = use_signal(String::new);
    let mut shown: Vec<User> = users
        .iter()
        .filter(|u| words_match(&search.read(), &[&rows::display_name(u), u.address()]))
        .cloned()
        .collect();
    order_by_roles(&mut shown, &roles, table.sort_param().as_deref(), &reads);
    let table_rows = rows::rows(&shown, &roles, &reads);
    // A user manager selects no administrator, so a bulk delete never offers what the server refuses (issue #1113).
    let closed = closed_accounts(Giver::of(&st).as_ref(), &shown, &roles);
    rsx! {
        DataTable {
            table,
            columns,
            rows: table_rows,
            loading,
            // The selection is for the bulk delete only: none for a person who may not delete users (issue #546).
            selectable: deletes,
            closed,
            toolbar: rsx! { ListSearch { value: search, label: t!("users-users-search"), testid: "user-search" } },
            bulk: vec![BulkAction::new("delete", &t!("common-delete")).danger()],
            on_bulk: move |(action, ids): (String, Vec<String>)| {
                if action == "delete" { bulk_ids.set(ids); }
            },
            on_open: move |id: String| st.navigate(Route::Users(users::Route::User(id))),
            noun: t!("users-users-noun-user"),
            nouns: t!("users-users-nouns-users"),
            empty: t!("users-users-no-users-yet"),
            testid: "users-table",
            row_testid: "user-row",
        }
        if !bulk_ids().is_empty() {
            Confirm { title: t!("users-users-delete-selected-users"), text: t!("common-they-will-no-longer-be"),
                confirm_label: t!("users-users-delete-users"),
                on_confirm: move |_| actions::delete_many(st, table, bulk_ids),
                on_close: move |_| bulk_ids.set(vec![]) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, name: &str) -> Role {
        Role {
            id: id.into(),
            name: name.into(),
            ..Role::default()
        }
    }

    fn holder(id: &str, roles: &[&str]) -> User {
        User {
            id: id.into(),
            roles: Some(roles.iter().map(|r| r.to_string()).collect()),
            ..User::default()
        }
    }

    fn ids(users: &[User]) -> Vec<&str> {
        users.iter().map(|u| u.id.as_str()).collect()
    }

    // The closest test is `roles_show_by_name` (`rows.rs`); it cannot be extended, because it is about the words of one row, not the
    // order of the list. The server sorts by stored columns only, and it holds the ids of the roles, not their names (issue #546 review:
    // Role was the only header without a sort arrow).
    #[test]
    fn the_role_column_sorts_by_the_names_of_the_roles() {
        let roles = [role("r1", "Editor"), role("r2", "Author")];
        let mut people = vec![holder("a", &["r1"]), holder("b", &["r2"]), holder("c", &[])];
        let all = Reads::default();
        order_by_roles(&mut people, &roles, Some("roles"), &all);
        assert_eq!(
            ids(&people),
            ["c", "b", "a"],
            "no role, then Author, then Editor"
        );
        order_by_roles(&mut people, &roles, Some("-roles"), &all);
        assert_eq!(ids(&people), ["a", "b", "c"]);
        let before = ids(&people)
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>();
        order_by_roles(&mut people, &roles, Some("email"), &all);
        order_by_roles(&mut people, &roles, Some("roles"), &all.without("roles"));
        assert_eq!(
            ids(&people),
            before,
            "another column, and roles that are not shown, keep the server's order"
        );
        assert!(
            server_sort(Some("-roles".into()), &Reads::default()).is_none()
                && server_sort(Some("email".into()), &Reads::default()).as_deref() == Some("email")
        );
        let names = Reads::only(&["first_name", "id"]);
        assert_eq!(server_sort(Some("-email".into()), &names), None);
        assert!(server_sort(Some("-first_name".into()), &names).is_some());
    }
}
