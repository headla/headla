//! The card of one provider in the provider settings: turn it on, the client id and secret (the secret is only ever written), the
//! address of the provider, the redirect address to give the provider, and who may sign up with it.

use super::address;
use super::form::{changes, is_empty, Form};
use crate::app::state::AppState;
use crate::components::{CopyButton, SelectField, Switch, TagsInput, TextField, WarningAlert};
use crate::features::auth::api::providers;
use crate::i18n::{isolate, t};
use crate::platform::location;
use dioxus::prelude::*;
use headla_wire::access::Role;
use headla_wire::providers::ProviderSettings;

/// The roles a new account may get: every role that is not built in and not a superuser's.
pub fn role_options(roles: &[Role]) -> Vec<(String, String)> {
    roles
        .iter()
        .filter(|r| !r.built_in && !r.is_superuser)
        .map(|r| (r.id.clone(), r.name.clone()))
        .collect()
}

/// The address to give the provider `id`, which breaks only after a slash, with a button that copies it.
#[component]
pub fn RedirectAddress(id: String, address: String) -> Element {
    rsx! {
        div { class: "field",
            div { class: "label", {t!("auth-providers-redirect-address")} }
            div { class: "redirect-row",
                div { class: "redirect-box", tabindex: "0", "data-testid": "provider-redirect-{id}",
                    span { class: "redirect-text",
                        for piece in address::segments(&address) {
                            if piece.ends_with('/') {
                                span { "{piece}" wbr {} }
                            } else {
                                span { "{piece}" }
                            }
                        }
                    }
                }
                CopyButton { text: address.clone(), label: t!("auth-providers-copy-redirect"), testid: "provider-redirect-copy-{id}", icon_only: true }
            }
            div { class: "description", {t!("auth-providers-redirect-address-help")} }
        }
    }
}

#[component]
pub fn ProviderCard(saved: ProviderSettings, roles: Vec<Role>) -> Element {
    let st = use_context::<AppState>();
    let mut f = use_signal(|| Form::of(&saved));
    let id = saved.id.clone();
    let before = saved.clone();
    let save = move |_| {
        let (id, body) = (before.id.clone(), changes(&before, &f.peek()));
        spawn(async move {
            if is_empty(&body) {
                return st.notify(t!("common-nothing-to-save"), false);
            }
            match providers::save(st, &id, &body).await {
                Ok(_) => {
                    st.notify(t!("auth-providers-settings-saved"), false);
                    st.bump();
                }
                Err(e) => st.notify(e, true),
            }
        });
    };
    let now = f();
    let hint = if saved.default_issuer.is_empty() {
        t!("auth-providers-issuer-required")
    } else {
        t!(
            "auth-providers-issuer-default",
            issuer = isolate(&saved.default_issuer)
        )
    };
    let secret_hint = if saved.secret_saved {
        t!("auth-providers-secret-saved")
    } else {
        t!("auth-providers-secret-needed")
    };
    let page = location::origin();
    let mismatch = address::differs(&page, &saved.redirect_uri);
    let origin = address::origin_of(&saved.redirect_uri).to_string();
    rsx! {
        div { class: "card", "data-testid": "provider-settings-{id}",
            h3 { class: "card-title", "{saved.label}" }
            div { class: "stack", style: "margin-top:0.75rem",
                Switch { label: t!("auth-providers-turn-on", provider = isolate(&saved.label)), checked: now.enabled, testid: "provider-enabled-{id}", onchange: move |v| f.write().enabled = v }
                RedirectAddress { id: id.clone(), address: saved.redirect_uri.clone() }
                // Its own group of the card, with the card's gap above it, so it does not read as a note on the address (review of #433).
                if mismatch {
                    WarningAlert { title: t!("auth-providers-address-differs-title"), testid: "provider-address-warning-{id}",
                        div { class: "address-pair",
                            div { {t!("auth-providers-address-differs-page")} " " strong { "{page}" } }
                            div { {t!("auth-providers-address-differs-return")} " " strong { "{origin}" } }
                        }
                        div { class: "address-advice", {t!("auth-providers-address-differs", page = isolate(&page), address = isolate(&origin))} }
                    }
                }
                TextField { label: t!("auth-providers-client-id"), value: now.client_id.clone(), testid: "provider-client-id-{id}", oninput: move |v| f.write().client_id = v }
                TextField { label: t!("auth-providers-client-secret"), value: now.secret.clone(), kind: "password", testid: "provider-secret-{id}", description: secret_hint, oninput: move |v| f.write().secret = v }
                TextField { label: t!("auth-providers-issuer"), value: now.issuer.clone(), testid: "provider-issuer-{id}", description: hint, oninput: move |v| f.write().issuer = v }
                Switch { label: t!("auth-providers-signup"), checked: now.signup, testid: "provider-signup-{id}", onchange: move |v| f.write().signup = v }
                if now.signup {
                    SelectField { label: t!("auth-providers-signup-role"), value: now.role.clone(), options: role_options(&roles), testid: "provider-role-{id}", description: t!("auth-providers-signup-role-help"), onchange: move |v| f.write().role = v }
                    div { class: "field",
                        div { class: "label", {t!("auth-providers-domains")} }
                        TagsInput { value: now.domains.clone(), testid: "provider-domains-{id}", aria_label: t!("auth-providers-domains"), onchange: move |v| f.write().domains = v }
                        div { class: "description", {t!("auth-providers-domains-help")} }
                    }
                }
                Switch { label: t!("auth-providers-trust-mfa"), checked: now.trust_mfa, testid: "provider-trust-mfa-{id}", onchange: move |v| f.write().trust_mfa = v }
            }
            div { class: "row end", style: "margin-top:0.75rem",
                button { class: "btn btn-filled", "data-testid": "provider-save-{id}", onclick: save, {t!("common-save")} }
            }
        }
    }
}
