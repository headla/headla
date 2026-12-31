//! The "In plain words" box above the Access table: what the whole role may do, as short sentences (`plain::lines`),
//! what its bases and access policies give counted, and those named (issues #1471, #1558).

use super::access_table::resources_of;
use super::joined::{access_of, sources_that_count};
use super::plain::{base_line, heading, lines_by};
use super::subject::subject;
use crate::app::state::AppState;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::access::{AccessPolicy, Grant, Policy, Role};

/// The sentences about what `role` may do, its bases and access policies counted, with the labels of the fields and choices.
fn sentences(
    st: AppState,
    (role, who): (&str, &str),
    roles: &[Role],
    held: (&[Grant], &[Policy]),
) -> Vec<String> {
    let schema = st.schema.read().clone().unwrap_or_default();
    let name = |collection: &str, field: &str, value: Option<&str>| {
        let info = schema
            .collections
            .iter()
            .find(|c| c.name == collection)
            .and_then(|c| c.fields.iter().find(|f| f.field == field));
        match (info, value) {
            (Some(f), Some(v)) => f.value_text(v),
            (Some(f), None) => f.title(),
            (None, v) => v.unwrap_or(field).to_string(),
        }
    };
    let (grants, policies) = access_of(roles, held, role);
    lines_by((role, who), &grants, &policies, &resources_of(st), &name)
}

#[component]
pub fn PlainBox(
    role: Role,
    roles: Vec<Role>,
    grants: Vec<Grant>,
    policies: Vec<Policy>,
    access_policies: Vec<AccessPolicy>,
) -> Element {
    let st = use_context::<AppState>();
    let who = subject(&role.id, &role.name);
    let base = base_line(&sources_that_count(
        &roles,
        &access_policies,
        &grants,
        &role.id,
    ));
    let said = if role.is_superuser {
        vec![]
    } else {
        sentences(st, (&role.id, &who), &roles, (&grants, &policies))
    };
    let head = heading(&role, &who, !said.is_empty());
    rsx! {
        section { class: "plain-box", "aria-labelledby": "plain-words-title", "data-testid": "plain-words",
            h3 { id: "plain-words-title", class: "plain-title", {t!("access-plain-title")} }
            if let Some(head) = head {
                p { class: "plain-head", "{head}" }
            }
            if !said.is_empty() {
                ul { class: "plain-list",
                    for line in said {
                        li { key: "{line}", "{line}" }
                    }
                }
            }
            if let Some(base) = base {
                p { class: "plain-base", "data-testid": "plain-base", "{base}" }
            }
        }
    }
}
