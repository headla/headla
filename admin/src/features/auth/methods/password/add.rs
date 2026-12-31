//! Add a password to an account a provider made (issue #127). The person proves it is them by signing in again with the provider
//! (which brings back a ticket for a few minutes), then chooses the password; the provider stays a way to sign in.

use super::account::{min_length, problem_new};
use crate::app::state::AppState;
use crate::components::TextField;
use crate::features::auth::api::providers;
use crate::features::auth::components::landing::FRESH;
use crate::i18n::{isolate, t};
use crate::platform::location;
use dioxus::prelude::*;

/// Go to the provider to sign in again.
fn confirm(st: AppState, provider: String, mut error: Signal<String>) {
    spawn(async move {
        match providers::confirm(st, &provider).await {
            Ok(url) => location::assign(&url),
            Err(e) => error.set(e),
        }
    });
}

/// Choose the password, with the ticket of the fresh sign-in.
fn add(st: AppState, boxes: (Signal<String>, Signal<String>), done: EventHandler<()>) {
    let (mut new, mut again) = boxes;
    if let Some(p) = problem_new(&new(), &again(), min_length(st)) {
        return st.notify(p, true);
    }
    spawn(async move {
        let (ticket, password) = (FRESH(), new.peek().clone());
        match providers::add_password(st, &ticket, &password).await {
            Ok(()) => {
                *FRESH.write() = String::new();
                new.set(String::new());
                again.set(String::new());
                st.notify(t!("auth-providers-password-added"), false);
                done.call(());
            }
            Err(e) => st.notify(e, true),
        }
    });
}

/// The card of an account that has no password. `provider` is a provider the account has (id and label).
#[component]
pub fn AddPasswordCard(provider: Option<(String, String)>, on_added: EventHandler<()>) -> Element {
    let st = use_context::<AppState>();
    let new = use_signal(String::new);
    let again = use_signal(String::new);
    let error = use_signal(String::new);
    let proved = !FRESH().is_empty();
    let min = min_length(st);
    rsx! {
        div { class: "card", "data-testid": "add-password-card",
            h3 { class: "card-title", {t!("auth-providers-add-title")} }
            p { class: "dimmed", style: "margin-top:0", {t!("auth-providers-add-text")} }
            if proved {
                div { class: "grid-2",
                    TextField { label: t!("common-new-password"), value: new(), kind: "password", testid: "add-password-new", oninput: move |v| { let mut n = new; n.set(v) } }
                    TextField { label: t!("auth-password-repeat-new-password"), value: again(), kind: "password", testid: "add-password-repeat", oninput: move |v| { let mut a = again; a.set(v) } }
                }
                p { class: "dimmed small", style: "margin:0.5rem 0 0", {t!("auth-password-at-least-characters-and-not", min = min)} }
                div { class: "row end", style: "margin-top:0.75rem",
                    button { class: "btn btn-filled", "data-testid": "add-password", onclick: move |_| add(st, (new, again), on_added), {t!("auth-providers-add-button")} }
                }
            } else if let Some((id, label)) = provider {
                if !error().is_empty() {
                    div { class: "auth-error", role: "alert", "{error}" }
                }
                div { class: "row end", style: "margin-top:0.75rem",
                    button { class: "btn btn-filled", "data-testid": "add-password-confirm", onclick: move |_| confirm(st, id.clone(), error), {t!("auth-providers-confirm-button", provider = isolate(&label))} }
                }
            }
        }
    }
}
