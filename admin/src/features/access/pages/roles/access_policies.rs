//! "Policies" of a role (issue #1369), a block of the Details tab: the access policies attached to it as a list with "Detach" on each,
//! and "Attach policy", a select of the others. The members of a role get what its policies grant (a "No" of a policy wins); the Access
//! table shows those cells read-only with "from <policy>". The public role, the signed-in role and the Administrator role take no policy.

use super::actions;
use super::base::base_shown;
use crate::app::state::AppState;
use crate::components::SelectField;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_wire::access::{AccessPolicy, Role};

/// Does the Details tab of `role` show "Policies"? The same roles that have a base: not the built-in roles, not the Administrator role.
pub fn policies_shown(role: &Role) -> bool {
    base_shown(role)
}

/// The policies attached to `role`, by name; an id that names no policy (one just deleted) is left out.
pub fn attached<'a>(role: &Role, all: &'a [AccessPolicy]) -> Vec<&'a AccessPolicy> {
    all.iter()
        .filter(|p| role.access_policies.contains(&p.id))
        .collect()
}

/// The policies "Attach policy" offers: all that are not attached yet.
pub fn attachable<'a>(role: &Role, all: &'a [AccessPolicy]) -> Vec<&'a AccessPolicy> {
    all.iter()
        .filter(|p| !role.access_policies.contains(&p.id))
        .collect()
}

/// The block: the attached policies, each with Detach, and the select that attaches another. `locked`: the person may only read
/// roles, so the list is plain words with no buttons and no select.
#[component]
pub fn PoliciesBlock(role: Role, policies: Vec<AccessPolicy>, locked: bool) -> Element {
    let st = use_context::<AppState>();
    let list = attached(&role, &policies);
    let options: Vec<(String, String)> = attachable(&role, &policies)
        .into_iter()
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect();
    let id = role.id.clone();
    rsx! {
        div { class: "divider" }
        div { class: "field", "data-testid": "role-policies",
            div { class: "label", id: "role-policies-label", {t!("access-policies")} }
            div { class: "description", {t!("access-policies-help")} }
            if list.is_empty() {
                div { class: "dimmed", "data-testid": "role-policies-none", {t!("access-policies-none")} }
            }
            ul { class: "role-policies", "aria-labelledby": "role-policies-label",
                for p in list {
                    li { key: "{p.id}", class: "row between", "data-testid": "role-policy-{p.id}",
                        span { class: "role-policy-name", "{p.name}" }
                        if !locked {
                            button {
                                class: "btn btn-default btn-sm", r#type: "button", "data-testid": "role-policy-detach-{p.id}",
                                "aria-label": t!("access-policies-detach-named", policy = isolate(&p.name)),
                                onclick: { let (role, policy) = (role.id.clone(), p.id.clone()); move |_| actions::attach(st, role.clone(), policy.clone(), false) },
                                {t!("access-policies-detach")}
                            }
                        }
                    }
                }
            }
            if !locked && !options.is_empty() {
                SelectField {
                    label: t!("access-policies-attach"), value: String::new(), testid: "role-policy-attach", options,
                    onchange: move |policy: String| if !policy.is_empty() { actions::attach(st, id.clone(), policy, true) },
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "access_policies_tests.rs"]
mod tests;
