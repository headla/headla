//! One policy on a page of its own: the way back, its name and actions (Rename, Delete) in the header, the note that it gives nothing
//! by itself, then the Access table of the policy. A policy has no Members and no Two-factor tab: its one tab is Permissions.

use super::actions;
use super::modal::PolicyModal;
use crate::app::state::{AppState, Rights};
use crate::components::{
    Breadcrumbs, Confirm, Crumb, ErrorAlert, MenuItem, PageHead, ReadOnlyNotice, Tabs,
};
use crate::features::access;
use crate::features::access::api as access_api;
use crate::features::access::pages::roles::access_table::AccessTable;
use crate::features::access::pages::roles::ROLES;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::access::{AccessPolicy, Grant, Policy};

/// The (key, label) of the tabs of a policy: only Permissions.
pub fn tabs() -> Vec<(String, String)> {
    vec![("permissions".to_string(), t!("access-tab-permissions"))]
}

/// The test ids of the entries of the menu, in order: Rename for a person who may change roles, Delete for one who may delete them.
pub fn menu_entries(r: Rights) -> Vec<&'static str> {
    let mut out = vec![];
    if r.change {
        out.push("policy-rename");
    }
    if r.delete {
        out.push("policy-delete-header");
    }
    out
}

/// The note above the Access table: a policy that no role holds gives nothing yet; one in use says how many roles use it.
pub fn note_of(p: &AccessPolicy) -> String {
    if p.roles.is_empty() {
        t!("access-policies-gives-nothing")
    } else {
        t!(
            "access-policies-used-by-roles",
            roles = super::list::roles_text(p)
        )
    }
}

/// Everything the page shows, loaded together.
#[derive(Clone, PartialEq, Default)]
struct PolicyData {
    policies: Vec<AccessPolicy>,
    grants: Vec<Grant>,
    row_policies: Vec<Policy>,
}

async fn load(st: AppState, id: String) -> Result<PolicyData, String> {
    Ok(PolicyData {
        policies: access_api::access_policies(st).await?,
        grants: access_api::grants_of(st, &id).await?,
        row_policies: access_api::policies_of(st, &id).await?,
    })
}

#[component]
pub fn PolicyPage(id: String) -> Element {
    let st = use_context::<AppState>();
    let load_id = id.clone();
    let data = use_resource(move || {
        let id = load_id.clone();
        async move {
            let _ = (st.version)();
            load(st, id).await
        }
    });
    let tab = use_signal(|| "permissions".to_string());
    let mut confirm = use_signal(|| false);
    let mut renaming = use_signal(|| false);
    let data = match &*data.read() {
        None => {
            return rsx! { PageHead { icon: "clipboard-check", title: t!("access-policies-title") } }
        }
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.clone() } },
        Some(Ok(d)) => d.clone(),
    };
    let Some(policy) = data.policies.iter().find(|p| p.id == id).cloned() else {
        return rsx! {
            PageHead { icon: "clipboard-check", title: t!("access-policies-title") }
            div { class: "empty", "data-testid": "policy-missing", {t!("access-policies-not-found")} }
        };
    };
    let rights = Rights::of(&st, ROLES);
    let menu: Vec<MenuItem> = menu_entries(rights)
        .into_iter()
        .map(|entry| match entry {
            "policy-rename" => MenuItem::new(
                &t!("access-policies-rename"),
                entry,
                EventHandler::new(move |_| renaming.set(true)),
            ),
            _ => MenuItem::asks_to_delete(&t!("access-policies-delete"), entry, confirm),
        })
        .collect();
    let delete_id = id.clone();
    rsx! {
        Breadcrumbs { crumbs: vec![Crumb::to(&t!("access-policies-title"), Route::Access(access::Route::Policies(None))), Crumb::here(&policy.name)] }
        PageHead { icon: "clipboard-check", title: policy.name.clone(), subtitle: policy.description.clone(), more: menu, bar: t!("access-policies-actions") }
        if rights.read_only() {
            ReadOnlyNotice { title: t!("access-policies-read-only"), text: t!("common-read-only-why") }
        }
        div { class: "role-page", "data-testid": "policy-page",
            Tabs { tabs: tabs(), active: tab }
            div { class: "card flush role-body",
                p { class: "dimmed policy-note", "data-testid": "policy-note", {note_of(&policy)} }
                AccessTable {
                    roles: Vec::new(), grants: data.grants.clone(), policies: data.row_policies.clone(), current: id.clone(),
                    who: t!("access-policies-subject"), locked: !rights.change,
                }
            }
        }
        if renaming() {
            PolicyModal { open: renaming, existing: Some(policy.clone()) }
        }
        if confirm() {
            Confirm {
                title: t!("access-policies-delete-title"), text: t!("access-policies-delete-text"), confirm_label: t!("access-policies-delete"),
                on_confirm: move |_| actions::delete_policy(st, delete_id.clone(), confirm), on_close: move |_| confirm.set(false),
            }
        }
    }
}
