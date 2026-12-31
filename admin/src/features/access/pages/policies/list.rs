//! The policy list: a data table with a search box; a policy opens its own page.

use crate::app::state::AppState;
use crate::components::{
    data_table::{sort_rows, Column, DataTable, Row, Table},
    words_match, ListSearch,
};
use crate::features::access;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::SortKey;
use headla_wire::access::AccessPolicy;

/// The columns of the list, both sortable.
pub fn columns(phone: bool) -> Vec<Column> {
    vec![
        Column::new("name", &t!("common-name"))
            .sortable()
            .min(if phone { 140 } else { 200 })
            .grow(),
        Column::new("description", &t!("common-description"))
            .sortable()
            .min(280)
            .grow(),
        Column::new("roles", &t!("access-policies-used-by"))
            .sortable()
            .min(if phone { 170 } else { 140 }),
    ]
}

/// A policy with no description reads as a dash, never an empty cell.
fn description_of(p: &AccessPolicy) -> String {
    match p.description.trim() {
        "" => "—".to_string(),
        text => text.to_string(),
    }
}

/// How many roles hold the policy: "No roles", "1 role", "3 roles".
pub fn roles_text(p: &AccessPolicy) -> String {
    t!("access-policies-roles", count = p.roles.len())
}

fn row(p: &AccessPolicy) -> Row {
    let description = description_of(p);
    let (name, shown, roles) = (p.name.clone(), description.clone(), roles_text(p));
    let cell_roles = roles.clone();
    Row {
        id: p.id.clone(),
        cells: vec![
            rsx! { span { "{name}" } },
            rsx! { span { class: "dimmed role-desc", "{shown}" } },
            rsx! { span { class: "dimmed", "{cell_roles}" } },
        ],
        text: vec![p.name.clone(), description.clone(), roles.clone()],
        title: p.name.clone(),
        shown: vec![],
        details: vec![
            (t!("common-name"), p.name.clone()),
            (t!("common-description"), description),
            (t!("access-policies-used-by"), roles),
        ],
        open: Some(Route::Access(access::Route::Policies(Some(p.id.clone())))),
        changes: vec![],
    }
}

/// The policies in the order of the table's `sort` parameter (the API hands them over whole); no sort keeps their order.
pub fn sorted(mut policies: Vec<AccessPolicy>, sort: Option<String>) -> Vec<AccessPolicy> {
    sort_rows(
        &mut policies,
        sort,
        &["name", "description", "roles"],
        |p, column| match column {
            "roles" => SortKey::Num(p.roles.len() as f64),
            "description" => SortKey::text(&p.description),
            _ => SortKey::text(&p.name),
        },
    );
    policies
}

/// The policies that the words in the search box are part of the name or the description of.
pub fn matching(policies: &[AccessPolicy], words: &str) -> Vec<AccessPolicy> {
    policies
        .iter()
        .filter(|p| words_match(words, &[&p.name, &p.description]))
        .cloned()
        .collect()
}

#[component]
pub fn PolicyTable(
    table: Table,
    columns: Vec<Column>,
    policies: Vec<AccessPolicy>,
    loading: bool,
    search: Signal<String>,
) -> Element {
    let st = use_context::<AppState>();
    let shown = sorted(matching(&policies, &search.read()), table.sort_param());
    rsx! {
        DataTable {
            table, columns, rows: shown.iter().map(row).collect(), loading, open_panel: false, fill: false,
            toolbar: rsx! { ListSearch { value: search, label: t!("access-policies-search"), testid: "policy-search" } },
            on_open: move |id: String| st.navigate(Route::Access(access::Route::Policies(Some(id)))),
            noun: t!("access-policies-noun"), nouns: t!("access-policies-nouns"), empty: t!("access-policies-none-yet"),
            testid: "policy-cards", row_testid: "policy-row-{{id}}",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: `members_text` in `roles/role_list.rs` (its own module test, one word per count); it cannot be extended, because
    // it words members, and this words the roles that hold a policy, which also has "No roles".
    // Closest test: the one below sorts nothing; no list test of policies sorts, so this one drives `sorted` itself (members sort in `members_tab`, untested).
    #[test]
    fn a_click_on_a_header_sorts_the_policies() {
        let policy = |name: &str, description: &str, roles: usize| AccessPolicy {
            name: name.into(),
            description: description.into(),
            roles: (0..roles).map(|i| format!("r{i}")).collect(),
            ..Default::default()
        };
        let all = vec![
            policy("b", "z", 10),
            policy("A", "y", 2),
            policy("c", "x", 1),
        ];
        let order = |sort: &str| -> Vec<String> {
            sorted(all.clone(), Some(sort.into()))
                .into_iter()
                .map(|p| p.name)
                .collect()
        };
        assert_eq!(order("name"), ["A", "b", "c"], "text, no regard to case");
        assert_eq!(order("-name"), ["c", "b", "A"]);
        assert_eq!(order("description"), ["c", "A", "b"]);
        assert_eq!(order("roles"), ["c", "A", "b"], "numbers: 2 before 10");
        assert_eq!(order("-roles"), ["b", "A", "c"]);
        let none: Vec<String> = sorted(all.clone(), None)
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(none, ["b", "A", "c"], "no sort keeps the order");
    }

    #[test]
    fn the_list_says_how_many_roles_hold_a_policy() {
        let policy = |n: usize| AccessPolicy {
            roles: (0..n).map(|i| format!("r{i}")).collect(),
            ..Default::default()
        };
        assert_eq!(roles_text(&policy(0)), "No roles");
        assert_eq!(roles_text(&policy(1)), "1 role");
        assert_eq!(roles_text(&policy(3)), "3 roles");
        let names: Vec<String> = columns(false).iter().map(|c| c.label.clone()).collect();
        assert_eq!(names, ["Name", "Description", "Used by"]);
        let cells = row(&policy(2));
        assert_eq!(cells.text.last().map(String::as_str), Some("2 roles"));
        assert_eq!(cells.cells.len(), columns(false).len());
    }
}
