//! The places that draw the sign-in methods the server lists: the methods area of the sign-in page and the rows of the account
//! page. Both read `GET /auth/methods` and draw the view of each method by its id.

use super::landing::{self, Landing};
use super::method_view::{MethodInfo, SignInCtx, SignInView};
use super::provider_return::{PendingCode, ProviderError};
use crate::api::panel_refusal;
use crate::features::auth::api as auth_api;
use crate::features::auth::methods::{listed, view};
use crate::i18n::t;
use dioxus::prelude::*;

/// The methods the server lists; None while the list is being read.
fn use_methods() -> Option<Vec<MethodInfo>> {
    let answer = use_resource(auth_api::session::methods);
    let found = answer.read().as_ref().map(|a| match a {
        Ok(v) => listed(v),
        Err(_) => vec![MethodInfo::password()],
    });
    found
}

/// The sign-in page's methods: the view of each method the server lists and the admin has a view for, one under the other.
#[component]
pub fn SignInMethods(#[props(default)] demo: bool) -> Element {
    // The address a provider's flow came back to (once: it is cleared as it is read). Why it did not work joins the reason a renewal
    // may have left, so the page says one of them, and a new sign-in forgets it.
    let pending = use_hook(|| {
        match if demo {
            Landing::Nothing
        } else {
            landing::take()
        } {
            Landing::Pending(ticket) => Some(ticket),
            Landing::Error(code) => {
                panel_refusal::landed(code);
                None
            }
            _ => None,
        }
    });
    if let Some(ticket) = pending {
        return rsx! { PendingCode { ticket } };
    }
    let Some(methods) = use_methods() else {
        return rsx! { div { class: "stack", "data-testid": "login-methods-loading", "aria-busy": "true" } };
    };
    let views: Vec<(MethodInfo, &'static dyn SignInView)> = methods
        .into_iter()
        .filter_map(|m| view(&m.id).map(|v| (m, v)))
        .collect();
    // Providers are one group: "or" stands before it, not between two of its buttons.
    let redirect: Vec<bool> = views.iter().map(|(m, _)| m.flow == "redirect").collect();
    let separated: Vec<bool> = (0..redirect.len())
        .map(|i| i > 0 && !(redirect[i] && redirect[i - 1]))
        .collect();
    rsx! {
        div { class: "stack", "data-testid": "login-methods",
            if let Some(code) = panel_refusal::WHY() {
                ProviderError { code }
            }
            for (i, (method, v)) in views.into_iter().enumerate() {
                div { key: "{method.id}", class: "stack",
                    if separated[i] {
                        div { class: "auth-or", role: "separator", "data-testid": "login-or", {t!("auth-methods-or")} }
                    }
                    div { class: "stack", "data-testid": "sign-in-{method.id}", "data-flow": "{method.flow}",
                        {v.sign_in(&SignInCtx { method: method.clone(), demo })}
                    }
                }
            }
        }
    }
}

/// One method as the components gallery draws it: the view of the method with the sample the view gives, doing nothing.
#[component]
pub fn SignInDemo(id: String) -> Element {
    let Some(v) = view(&id) else {
        return rsx! {};
    };
    let method = v.gallery().info;
    rsx! {
        div { class: "stack", "data-testid": "sign-in-demo-{id}", {v.sign_in(&SignInCtx { method, demo: true })} }
    }
}

/// The account page's rows, one for each method the server lists that has something to show there.
#[component]
pub fn AccountMethods() -> Element {
    let methods = use_methods().unwrap_or_else(|| vec![MethodInfo::password()]);
    rsx! {
        for method in methods {
            if let Some(v) = view(&method.id) {
                {v.account(&method)}
            }
        }
    }
}
