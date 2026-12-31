//! The "Create token" dialog. After the token is made the same dialog shows its
//! secret once, with a ready-to-copy example; closing it reloads the list.

use super::expiry::{end_of, ExpiryField};
use crate::app::state::AppState;
use crate::components::{expected_date, CopyButton, ErrorAlert, Modal, SelectField, TextField};
use crate::features::auth::api as auth_api;
use crate::i18n::{isolate, t, zone};
use crate::util::late::set_if_alive;
use dioxus::prelude::*;
use headla_core::ANON_ROLE;
use headla_wire::access::Role;

/// The roles a token may have: every role but the built-in visitor role.
pub fn choices(roles: &[Role]) -> Vec<(String, String)> {
    roles
        .iter()
        .filter(|r| r.id != ANON_ROLE)
        .map(|r| (r.id.clone(), r.name.clone()))
        .collect()
}

/// The secret, with a Copy button, and how to use it with a Copy button of its own. The example wraps, so no part of it is cut off (issue #262).
#[component]
fn Secret(secret: String) -> Element {
    let origin = crate::platform::location::origin();
    let example = format!("curl -H 'Authorization: Bearer {secret}' {origin}/items/articles");
    rsx! {
        div { class: "alert accent",
            div {
                div { class: "alert-title", {t!("auth-tokens-copy-this-token-now-it")} }
                div { class: "mono", style: "user-select:all;word-break:break-all", "data-testid": "new-token-secret", "{secret}" }
                CopyButton { text: secret.clone(), testid: "token-copy-secret" }
            }
        }
        p { class: "dimmed", style: "margin:0.75rem 0 0.375rem", {t!("auth-tokens-send-it-as-bearer-token")} }
        div { class: "code-block wrap", tabindex: "0", "data-testid": "token-example", "data-layout-ok": "text: the command wraps, nothing is cut off", "{example}" }
        CopyButton { text: example, testid: "token-copy-example" }
    }
}

#[component]
pub fn NewTokenModal(open: Signal<bool>, roles: Vec<Role>) -> Element {
    let st = use_context::<AppState>();
    let mut open = open;
    let options = choices(&roles);
    let first = options.first().map(|o| o.0.clone()).unwrap_or_default();
    let mut name = use_signal(String::new);
    let mut role = use_signal(move || first.clone());
    let mut expires = use_signal(String::new);
    let mut error = use_signal(String::new);
    let secret = use_signal(|| None::<String>);
    let mut close = move || open.set(false);
    let create = move |_| {
        error.set(String::new());
        let Some(ends) = end_of(&expires(), zone::clock_at) else {
            // Text that is no day stays in its box; it is not sent.
            let (label, expected) = (t!("auth-tokens-last-day"), expected_date("", ""));
            error.set(t!(
                "shared-typed-wrong",
                label = isolate(&label),
                expected = expected
            ));
            return;
        };
        let (name, role) = (name(), role());
        dioxus::core::spawn_forever(async move {
            match auth_api::tokens::create(st, &name, &role, &ends).await {
                // The list behind the dialog shows the new token at once, not when the dialog closes (issue #262).
                Ok(made) => {
                    set_if_alive(secret, made.secret);
                    st.bump();
                }
                Err(e) => {
                    set_if_alive(error, e);
                }
            }
        });
    };
    rsx! {
        Modal { title: t!("auth-tokens-create-api-token"), on_close: move |_| close(), testid: "token-modal",
            if let Some(s) = secret() {
                Secret { secret: s }
                div { class: "modal-foot",
                    button { class: "btn btn-filled", "data-testid": "token-done", onclick: move |_| close(), {t!("common-done")} }
                }
            } else {
                if !error().is_empty() { ErrorAlert { text: error() } }
                TextField { label: t!("common-name"), value: name(), required: true, placeholder: t!("auth-tokens-website-build"), oninput: move |v| name.set(v), testid: "token-name",
                    description: t!("auth-tokens-where-token-is-used-so") }
                SelectField { label: t!("common-role"), value: role(), options, required: true, onchange: move |v| role.set(v), testid: "token-role",
                    description: t!("auth-tokens-token-can-do-what-this") }
                ExpiryField { value: expires(), onchange: move |v: String| expires.set(v) }
                div { class: "modal-foot",
                    button { class: "btn btn-default", onclick: move |_| close(), {t!("common-cancel")} }
                    button { class: "btn btn-filled", "data-testid": "token-create", onclick: create, {t!("common-create-token")} }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::AUTHENTICATED_ROLE;

    #[test]
    fn the_built_in_anon_role_is_not_offered() {
        let role = |id: &str, name: &str| Role {
            id: id.into(),
            key: None,
            name: name.into(),
            ..Role::default()
        };
        let roles = vec![
            role(ANON_ROLE, "Anonymous"),
            role("editor", "Editor"),
            role(AUTHENTICATED_ROLE, "Signed in"),
        ];
        let ids: Vec<String> = choices(&roles).into_iter().map(|c| c.0).collect();
        assert_eq!(ids, vec!["editor", AUTHENTICATED_ROLE]);
    }
}
