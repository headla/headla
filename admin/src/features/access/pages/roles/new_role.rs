//! The "New role" dialog.

use crate::app::state::AppState;
use crate::components::{ErrorAlert, Modal, TextField};
use crate::features::access;
use crate::features::access::api as access_api;
use crate::i18n::t;
use crate::router::Route;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;
use headla_wire::access::NewRole;

#[component]
pub fn NewRoleModal(open: Signal<bool>) -> Element {
    let st = use_context::<AppState>();
    let mut open = open;
    let mut name = use_signal(String::new);
    let mut description = use_signal(String::new);
    let error = use_signal(String::new);
    let create = move |_| {
        let body = NewRole {
            name: name(),
            description: description(),
            ..NewRole::default()
        };
        dioxus::core::spawn_forever(async move {
            match access_api::create(st, &body).await {
                Ok(role) => {
                    set_if_alive(open, false);
                    st.notify(t!("access-roles-role-created"), false);
                    st.bump();
                    st.navigate(Route::Access(access::Route::Roles(Some(role.id))));
                }
                Err(e) => {
                    set_if_alive(error, e);
                }
            }
        });
    };
    rsx! {
        Modal { title: t!("access-roles-new-role"), on_close: move |_| open.set(false), testid: "role-modal",
            if !error().is_empty() { ErrorAlert { text: error() } }
            TextField { label: t!("common-name"), value: name(), required: true, placeholder: t!("access-roles-reviewer"), oninput: move |v| name.set(v), testid: "role-name" }
            TextField { label: t!("common-description"), value: description(), oninput: move |v| description.set(v) }
            div { class: "modal-foot",
                button { class: "btn btn-default", onclick: move |_| open.set(false), {t!("common-cancel")} }
                button { class: "btn btn-filled", onclick: create, {t!("common-create-role")} }
            }
        }
    }
}
