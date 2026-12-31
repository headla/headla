//! The role list: a data table with a search box; a role opens its own page.

use crate::app::state::AppState;
use crate::components::data_table::{Column, DataTable, Row, Table};
use crate::components::{words_match, ListSearch};
use crate::features::access;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::{ADMINISTRATOR_KEY, ANON_ROLE, AUTHENTICATED_ROLE};
use headla_wire::access::Role;

/// The columns of the list, every one sortable. On a phone each role is a card with every value on a line of its own under its column's
/// name, so no column is left out there (issue #546 review).
pub fn columns(phone: bool) -> Vec<Column> {
    vec![
        Column::new("name", &t!("common-role"))
            .sortable()
            .min(if phone { 140 } else { 180 })
            .grow(),
        Column::new("description", &t!("access-roles-description"))
            .sortable()
            .min(280)
            .grow(),
        Column::new("members", &t!("common-members"))
            .sortable()
            .min(if phone { 170 } else { 160 }),
        // A chip of one word: the room it does not need goes to the description (`.role-desc` keeps a clear gap before the members,
        // issue #546 review).
        Column::new("kind", &t!("common-kind")).sortable().min(120),
    ]
}

/// Who has the built-in roles that are given to people by themselves ("All visitors", "All signed-in users"), else the member count.
pub fn members_text(id: &str, count: usize) -> String {
    match id {
        ANON_ROLE => t!("access-roles-members-anon"),
        AUTHENTICATED_ROLE => t!("access-roles-members-signed-in"),
        _ => t!("access-roles-members", count = count),
    }
}

/// The kind of a role, in words: "Built in" (empty for a custom role). Full access is not a kind: it is what the role may do.
fn kind_text(built_in: bool) -> String {
    if built_in {
        t!("access-roles-built-in")
    } else {
        String::new()
    }
}

/// The kind of a role as a filled, tinted chip, the style of the Kind chips of the data model (issue #546 review): Built in, or Custom.
#[component]
fn KindBadges(built_in: bool) -> Element {
    rsx! {
        div { class: "row", style: "gap:0.25rem;flex-wrap:nowrap",
            if built_in {
                span { class: "badge violet kind-badge", {t!("access-roles-built-in")} }
            } else {
                span { class: "badge accent kind-badge", {t!("access-roles-custom")} }
            }
        }
    }
}

fn row(r: &Role) -> Row {
    // A role with no description reads as a dash, never an empty cell (review of #239).
    let description = match r.description.trim() {
        "" => "—".to_string(),
        text => text.to_string(),
    };
    let (id, name) = (r.id.clone(), r.name.clone());
    let members = members_text(&id, r.users.len());
    // The Administrator role is built in too: every project has it and it keeps its key (review of #239).
    let built_in = r.built_in || r.key.as_deref() == Some(ADMINISTRATOR_KEY);
    let kind = kind_text(built_in);
    let (cell_name, cell_desc, cell_members) = (name.clone(), description.clone(), members.clone());
    Row {
        id: id.clone(),
        cells: vec![
            rsx! { span { "{cell_name}" } },
            rsx! { span { class: "dimmed role-desc", "{cell_desc}" } },
            rsx! { span { class: "dimmed", "{cell_members}" } },
            rsx! { KindBadges { built_in } },
        ],
        text: vec![
            name.clone(),
            description.clone(),
            members.clone(),
            kind.clone(),
        ],
        title: name,
        shown: vec![],
        details: vec![
            (t!("access-roles-id"), id.clone()),
            (t!("access-roles-description"), description),
            (t!("common-members"), members),
            (
                t!("common-kind"),
                if kind.is_empty() {
                    t!("access-roles-custom")
                } else {
                    kind
                },
            ),
        ],
        open: Some(Route::Access(access::Route::Roles(Some(id)))),
        changes: vec![],
    }
}

pub fn rows(roles: &[Role]) -> Vec<Row> {
    roles.iter().map(row).collect()
}

/// The roles that the words in the search box are part of the name or the description of.
pub fn matching(roles: &[Role], words: &str) -> Vec<Role> {
    roles
        .iter()
        .filter(|r| words_match(words, &[&r.name, &r.description]))
        .cloned()
        .collect()
}

#[component]
pub fn RoleTable(
    table: Table,
    columns: Vec<Column>,
    roles: Vec<Role>,
    loading: bool,
    search: Signal<String>,
) -> Element {
    let st = use_context::<AppState>();
    let shown = matching(&roles, &search.read());
    rsx! {
        DataTable {
            table,
            columns,
            rows: rows(&shown),
            loading,
            open_panel: false,
            fill: false,
            toolbar: rsx! {
                ListSearch { value: search, label: t!("access-roles-search"), testid: "role-search" }
            },
            on_open: move |id: String| st.navigate(Route::Access(access::Route::Roles(Some(id)))),
            noun: t!("access-roles-noun-role"),
            nouns: t!("access-roles-nouns-roles"),
            empty: t!("access-roles-no-roles-yet"),
            testid: "role-cards",
            row_testid: "role-row-{{id}}",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_roles_are_given_automatically() {
        assert_eq!(members_text(ANON_ROLE, 0), "All visitors");
        assert_eq!(members_text(AUTHENTICATED_ROLE, 0), "All signed-in users");
        assert_eq!(members_text("editor", 1), "1 member");
        assert_eq!(members_text("editor", 3), "3 members");
        assert_eq!(kind_text(true), "Built-in");
        assert_eq!(kind_text(false), "");
        // Review of #239: the Administrator role is built in too, and an empty description reads as a dash.
        let role = |key: Option<&str>| Role {
            id: "r".into(),
            key: key.map(String::from),
            name: "Some role".into(),
            ..Role::default()
        };
        assert_eq!(row(&role(Some("administrator"))).text[3], "Built-in");
        assert_eq!(row(&role(Some("writers"))).text[3], "");
        assert_eq!(row(&role(None)).text[1], "—");
    }
}
