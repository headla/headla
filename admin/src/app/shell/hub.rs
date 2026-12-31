//! The Settings hub (issue #313): the pages that set the project up (the data model, roles, the developers' tools, the system, the project's own
//! settings) in one place, with a list of them at the side, each group under its own heading; Users and Activity are pages of daily work and have entries
//! of their own in the sidebar (issue #343). The sidebar has one entry, Settings, for those who may use any page of the hub; this list shows what
//! the person may use, in the order of the groups (`components::navigation::groups`), each under its heading (issue #360). A page of the hub keeps its address, so old links, bookmarks and the back button work as they did.

use super::groups::GROUPS;
use super::nav::{allowed, entry_of, find};
use crate::app::state::AppState;
use crate::components::{icons, Opt, Select};
use crate::i18n::t;
use crate::router::Need;
use dioxus::prelude::*;

/// Is the page that is open one of the hub? A page of the hub the person may not use is drawn without it (issue #544).
pub fn is_hub(st: AppState) -> bool {
    let route = st.route();
    entry_of(&route.section()).is_some() && st.may(&route.needs())
}

/// One entry of the list: the page with the test id `testid`.
#[component]
fn HubLink(testid: &'static str) -> Element {
    let st = use_context::<AppState>();
    let Some(entry) = find(testid) else {
        return rsx! {};
    };
    let target = (entry.route)();
    let active = st.route().section() == target.section();
    let href = target.path();
    let label = crate::i18n::text(entry.label, &[]);
    rsx! {
        a {
            id: "hub-link-{entry.testid}",
            class: if active { "hub-link active" } else { "hub-link" },
            "data-testid": "{entry.testid}",
            "aria-current": if active { "page" } else { "false" },
            href: "{href}",
            onclick: move |e: MouseEvent| {
                e.prevent_default();
                st.navigate(target.clone());
            },
            {icons::icon(entry.icon.0, entry.icon.1)}
            span { "{label}" }
        }
    }
}

/// The test ids of the pages the person may use, group by group, with the key of the group's heading (a group the person may use nothing of is
/// not listed, nor is its heading).
fn listed_groups(may: impl Fn(&Need) -> bool) -> Vec<(&'static str, Vec<&'static str>)> {
    let entries = allowed(may);
    GROUPS
        .iter()
        .map(|g| {
            let ids = entries
                .iter()
                .filter(|e| e.group == g.id)
                .map(|e| e.testid)
                .collect::<Vec<_>>();
            (g.heading, ids)
        })
        .filter(|(_, ids)| !ids.is_empty())
        .collect()
}

/// The test ids of every page of the hub, in the order the hub lists them (issue #623: the self-test step `role-areas` names them).
#[cfg(test)]
pub(crate) fn test_ids() -> Vec<&'static str> {
    listed_groups(|_| true)
        .into_iter()
        .flat_map(|(_, ids)| ids)
        .collect()
}

/// The list of the pages the person may use, each group under its own heading (issue #360: the heading says what the group holds).
#[component]
fn HubList() -> Element {
    let st = use_context::<AppState>();
    let groups = listed_groups(|need: &Need| st.may(need));
    // In the row that scrolls (a phone), the page that is open is brought into view.
    use_effect(move || {
        // The row is there once what the person may use is known (it is listed then).
        let _ = st.abilities.read();
        if let Some(e) = entry_of(&st.route().section()) {
            crate::platform::dom::scroll_row_to(".hub-nav", &format!("hub-link-{}", e.testid));
        }
    });
    let pick: Vec<(&'static str, &'static str)> = groups
        .iter()
        .flat_map(|(h, ids)| ids.iter().map(move |&id| (*h, id)))
        .collect();
    rsx! {
        div { class: "hub-side",
            h2 { id: "hub-title", class: "hub-title", "data-testid": "hub-title", {t!("common-settings")} }
            nav { class: "hub-nav", "aria-labelledby": "hub-title", "data-testid": "hub-nav", "data-ambient": "true",
                for (heading, ids) in groups {
                    h3 { key: "{heading}", class: "hub-title hub-group", "data-testid": "hub-group", {crate::i18n::text(heading, &[])} }
                    for id in ids {
                        HubLink { key: "{id}", testid: id }
                    }
                }
            }
            HubPick { listed: pick }
        }
    }
}

/// On a phone the list is one select beside the heading: every page is named whole, and the page starts one row lower, not two (issue #342:
/// the row that scrolled cut the words at both edges and hid four of six pages).
#[component]
fn HubPick(listed: Vec<(&'static str, &'static str)>) -> Element {
    let st = use_context::<AppState>();
    let here = entry_of(&st.route().section())
        .map(|e| e.testid.to_string())
        .unwrap_or_default();
    let options: Vec<Opt> = listed
        .iter()
        .filter_map(|&(heading, id)| {
            let entry = find(id)?;
            let group = crate::i18n::text(heading, &[]);
            Some(
                Opt::new(entry.testid, crate::i18n::text(entry.label, &[]))
                    .icon(entry.icon.0)
                    .group(&group),
            )
        })
        .collect();
    rsx! {
        div { class: "hub-pick",
            Select {
                value: here,
                options,
                aria_label: t!("common-settings"),
                testid: "hub-pick",
                searchable: false,
                onchange: move |v: String| {
                    if let Some(e) = find(&v) {
                        st.navigate((e.route)());
                    }
                },
            }
        }
    }
}

/// A page of the hub with the list beside it (above it on a phone); any other page as it is.
#[component]
pub fn HubFrame(children: Element) -> Element {
    let st = use_context::<AppState>();
    if !is_hub(st) {
        return rsx! { {children} };
    }
    rsx! {
        div { class: "hub", "data-testid": "hub",
            HubList {}
            div { class: "hub-page", {children} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `nav::nav_tests::users_and_activity_are_entries_of_the_sidebar_and_the_hub_holds_the_setup_pages`; it checks the list
    // of entries, not how the hub groups them under headings, and `listed_groups` is private to this file, so the check is here.
    #[test]
    fn the_hub_lists_each_group_under_its_own_heading_in_the_order_of_the_groups() {
        let all = listed_groups(|_| true);
        assert_eq!(
            all,
            vec![
                (
                    "settings-hub-group-data",
                    vec!["nav-model", "nav-roles", "nav-policies"]
                ),
                (
                    "settings-hub-group-developers",
                    vec!["nav-tokens", "nav-webhooks"]
                ),
                (
                    "settings-hub-group-project",
                    vec!["nav-settings", "nav-providers"]
                ),
                ("settings-hub-system", vec!["nav-jobs", "nav-server"]),
            ]
        );
        // A group the person may use nothing of is not listed, nor is its heading.
        let only = |area: &'static str| move |n: &Need| matches!(n, Need::Grant(on, _) if on.strip_prefix("headla:") == Some(area));
        let jobs_only = listed_groups(only("jobs"));
        assert_eq!(jobs_only, vec![("settings-hub-system", vec!["nav-jobs"])]);
        assert!(listed_groups(only("users")).is_empty());
    }
}
