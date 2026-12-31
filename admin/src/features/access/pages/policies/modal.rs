//! The "New policy" and "Rename policy" dialog: a name and a description.

use super::actions;
use crate::app::state::AppState;
use crate::components::{ErrorAlert, Modal, TextField};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::access::AccessPolicy;

/// `existing`: the policy that is renamed; none: a new one.
#[component]
pub fn PolicyModal(open: Signal<bool>, existing: Option<AccessPolicy>) -> Element {
    let st = use_context::<AppState>();
    let mut open = open;
    let mut name = use_signal(|| {
        existing
            .as_ref()
            .map(|p| p.name.clone())
            .unwrap_or_default()
    });
    let mut description = use_signal(|| {
        existing
            .as_ref()
            .map(|p| p.description.clone())
            .unwrap_or_default()
    });
    let error = use_signal(String::new);
    let title = if existing.is_some() {
        t!("access-policies-rename")
    } else {
        t!("access-policies-new")
    };
    let label = if existing.is_some() {
        t!("common-save")
    } else {
        t!("access-policies-create")
    };
    let save = move |_| {
        actions::save(st, existing.clone(), name(), description(), open, error);
    };
    rsx! {
        Modal { title, on_close: move |_| open.set(false), testid: "policy-modal",
            if !error().is_empty() { ErrorAlert { text: error() } }
            TextField { label: t!("common-name"), value: name(), required: true, placeholder: t!("access-policies-reviewing"), oninput: move |v| name.set(v), testid: "policy-name" }
            TextField { label: t!("common-description"), value: description(), oninput: move |v| description.set(v), testid: "policy-description" }
            div { class: "modal-foot",
                button { class: "btn btn-default", onclick: move |_| open.set(false), {t!("common-cancel")} }
                button { class: "btn btn-filled", "data-testid": "policy-save", onclick: save, {label} }
            }
        }
    }
}
