//! The members tab: who holds the role; add or remove people. Adding and removing change the roles of a person, so they need `update` on
//! users, and a list of fields on that grant has to have the roles (issue #1480); a person who may not do that reads the list only, with no Remove column and no way to add (issue #546). Nor does one who may not
//! read the roles of people (issue #1142): a change sends every role of the person, so it would take away those that are hidden.

use super::actions;
use crate::app::state::{AppState, Rights, Writes};
use crate::components::data_table::{sort_rows, use_table, Column, DataTable, Row};
use crate::components::{Opt, Select};
use crate::features::users::address_of;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::{SortKey, ANON_ROLE};
use headla_wire::users::User;

/// Does the person hold the role `current`? Someone whose roles are hidden does when the role itself names them (`holders`).
fn holds(u: &User, current: &str, holders: &[String]) -> bool {
    match &u.roles {
        Some(held) => held.iter().any(|r| r == current),
        None => holders.contains(&u.id),
    }
}

/// May the members be changed: with the right to change people and among `writes` their roles, and only when the roles of every person are known.
fn manages(change: bool, writes: &Writes, users: &[User]) -> bool {
    change && writes.field("roles") && users.iter().all(|u| u.roles.is_some())
}

/// The columns; the Remove buttons' column only for a person who may change who holds a role.
fn columns(manage: bool) -> Vec<Column> {
    let email = Column::new("email", &t!("access-roles-member"))
        .sortable()
        .min(240)
        .grow();
    let actions = manage.then(|| Column::new("actions", "").min(100));
    std::iter::once(email).chain(actions).collect()
}

fn row(st: AppState, u: &User, current: &str) -> Row {
    let uid = u.id.clone();
    let email = address_of(u);
    let rest: Vec<String> = u.held().iter().filter(|r| *r != current).cloned().collect();
    let (id, cell_email) = (uid.clone(), email.clone());
    Row {
        id: uid.clone(),
        cells: vec![
            rsx! { "{cell_email}" },
            rsx! { button { class: "btn btn-subtle btn-xs", onclick: move |_| actions::set_member_roles(st, id.clone(), rest.clone(), false), {t!("access-roles-remove")} } },
        ],
        text: vec![email.clone(), String::new()],
        title: email.clone(),
        shown: vec![],
        details: vec![(t!("common-email"), email)],
        open: None,
        changes: vec![],
    }
}

#[component]
fn AddMember(users: Vec<User>, current: String) -> Element {
    let st = use_context::<AppState>();
    let mut pick = use_signal(String::new);
    let others: Vec<&User> = users
        .iter()
        .filter(|u| !u.held().contains(&current))
        .collect();
    let add = {
        let users = users.clone();
        move |_| {
            let uid = pick();
            let Some(u) = users.iter().find(|u| u.id == uid) else {
                return;
            };
            let mut roles = u.held().to_vec();
            roles.push(current.clone());
            pick.set(String::new());
            actions::set_member_roles(st, uid, roles, true);
        }
    };
    rsx! {
        div { class: "toolbar",
            Select {
                value: pick(),
                options: others
                    .iter()
                    .map(|u| Opt::new(&u.id, address_of(u)))
                    .collect::<Vec<_>>(),
                aria_label: t!("access-roles-user-to-add"),
                placeholder: t!("access-roles-choose-user"),
                testid: "member-pick",
                class: "w-280",
                onchange: move |v: String| pick.set(v),
            }
            button { class: "btn btn-light btn-sm", disabled: pick().is_empty(), onclick: add, {t!("access-roles-add-member")} }
        }
    }
}

#[component]
pub fn MembersTab(
    users: Vec<User>,
    current: String,
    /// The ids of the people the role says hold it.
    holders: Vec<String>,
    built_in: bool,
) -> Element {
    if built_in {
        let text = if current == ANON_ROLE {
            t!("access-roles-every-request-without-token-uses")
        } else {
            t!("access-roles-every-signed-in-user-has")
        };
        return rsx! { div { class: "empty", "{text}" } };
    }
    let st = use_context::<AppState>();
    let manage = manages(
        Rights::of(&st, "headla:users").change,
        &Rights::changes(&st, "headla:users"),
        &users,
    );
    let columns = columns(manage);
    let table = use_table("members", &columns, 25);
    let mut members: Vec<User> = users
        .iter()
        .filter(|u| holds(u, &current, &holders))
        .cloned()
        .collect();
    sort_rows(&mut members, table.sort_param(), &["email"], |u, _| {
        SortKey::text(&address_of(u))
    });
    let table_rows: Vec<Row> = members.iter().map(|u| row(st, u, &current)).collect();
    rsx! {
        DataTable {
            table,
            columns,
            rows: table_rows,
            noun: t!("access-roles-noun-member"),
            nouns: t!("access-roles-nouns-members"),
            empty: t!("access-roles-nobody-has-this-role-yet"),
            testid: "members-list",
            row_testid: "member-row",
        }
        if manage {
            AddMember { users, current }
        }
    }
}

#[cfg(test)]
mod tests {
    // New: no test of this file exists; the closest, `actions_tests.rs`, holds what a change of members sends, not who is one.
    use super::*;

    #[test]
    fn members_with_hidden_roles_are_those_the_role_names_and_cannot_be_changed() {
        let person = |id: &str, roles: Option<&[&str]>| User {
            id: id.into(),
            roles: roles.map(|r| r.iter().map(|r| r.to_string()).collect()),
            ..User::default()
        };
        let holders = ["a".to_string(), "c".to_string()];
        let known = [person("a", Some(&["editor"])), person("b", Some(&[]))];
        assert!(holds(&known[0], "editor", &[]) && !holds(&known[0], "author", &holders));
        assert!(!holds(&known[1], "editor", &holders));
        let hidden = person("c", None);
        assert!(holds(&hidden, "editor", &holders) && !holds(&hidden, "editor", &[]));
        let whole = Writes::default();
        assert!(manages(true, &whole, &known) && !manages(false, &whole, &known));
        assert!(!manages(true, &whole, &[known[0].clone(), hidden]));
        // A list on the grant has to have the roles, which are all that a change of members sends (issue #1480).
        assert!(manages(true, &Writes::only(&["roles"]), &known));
        assert!(!manages(true, &Writes::only(&["status"]), &known));
    }
}
