//! Access policies (issue #1328): the list of policies (`/admin/policies`) and a page of its own for one policy
//! (`/admin/policies/{id}`). An open policy shows the Access table and its side panel of a role, working on the policy (the table takes
//! the id of its holder); it has no Members and no Two-factor tab. Its actions (Rename, Delete) are in the header.

mod actions;
mod list;
mod modal;
mod page;

#[cfg(test)]
mod policy_tests;

use crate::app::state::{AppState, Rights};
use crate::components::{Action, ErrorAlert, PageHead, ReadOnlyNotice};
use crate::features::access::api as access_api;
use crate::features::access::pages::roles::ROLES;
use crate::i18n::t;
use dioxus::prelude::*;
use list::PolicyTable;
use modal::PolicyModal;
use page::PolicyPage;

/// The list of policies, or the page of the policy that is open.
#[component]
pub fn PoliciesPage(selected: Option<String>) -> Element {
    match selected {
        None => rsx! { PolicyListPage {} },
        Some(id) => rsx! { PolicyPage { key: "{id}", id } },
    }
}

/// The policies as a table with a search box and the main action "New policy".
#[component]
fn PolicyListPage() -> Element {
    let st = use_context::<AppState>();
    let phone = crate::app::state::prefs::window_width() <= 600;
    let columns = list::columns(phone);
    let table = crate::components::data_table::use_table(
        if phone { "policies.phone" } else { "policies" },
        &columns,
        25,
    );
    let data = use_resource(move || async move {
        let _ = (st.version)();
        access_api::access_policies(st).await
    });
    let mut creating = use_signal(|| false);
    let search = use_signal(String::new);
    let rights = Rights::of(&st, ROLES);
    let loaded = data.read().clone();
    let policies = match loaded {
        Some(Ok(all)) => Some(all),
        Some(Err(said)) => return rsx! { ErrorAlert { text: said } },
        None => None,
    };
    rsx! {
        PageHead { icon: "clipboard-check",
            title: t!("access-policies-title"),
            subtitle: t!("access-policies-what-they-are"),
            stacked: rights.create,
            action: rights.create.then(|| Action::new(&t!("access-policies-new"), "new-policy", EventHandler::new(move |_| creating.set(true))).labelled()),
        }
        if rights.read_only() {
            ReadOnlyNotice { title: t!("access-policies-read-only"), text: t!("common-read-only-why") }
        }
        PolicyTable { table, columns, policies: policies.clone().unwrap_or_default(), loading: policies.is_none(), search }
        if creating() {
            PolicyModal { open: creating, existing: None }
        }
    }
}
