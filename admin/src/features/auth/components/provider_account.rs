//! The card of a provider in the account page (issue #127): whether the account is linked to it, and the buttons that link and unlink.
//! Both are sensitive, so the person proves who they are first (OWASP Authentication Cheat Sheet, "Require Re-authentication for
//! Sensitive Features"): the password (and a code), or, for an account that has no password, by signing in again with a provider the
//! account has, which brings back a ticket that is good for a few minutes.

use super::landing::FRESH;
use super::method_view::MethodInfo;
use super::reauth::Reauth;
use crate::api::Refused;
use crate::app::state::AppState;
use crate::components::Modal;
use crate::features::auth::api::{providers, session};
use crate::i18n::{isolate, t};
use crate::platform::location;
use dioxus::prelude::*;
use headla_wire::providers::SignInMethods;

/// What the person is doing that needs the proof.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Action {
    Link,
    Unlink(i64),
}

#[derive(Clone, Copy)]
struct Ctl {
    st: AppState,
    methods: Resource<Result<SignInMethods, String>>,
    ask: Signal<Option<Action>>,
    error: Signal<Refused>,
}

/// Do the action with the proof; a link goes on to the provider, an unlink is done here.
fn run(c: Ctl, (id, label): (String, String), action: Action, proof: providers::Proof) {
    let Ctl {
        st,
        mut methods,
        mut ask,
        mut error,
    } = c;
    spawn(async move {
        let done = match action {
            Action::Link => providers::link(st, &id, &proof)
                .await
                .map(|url| location::assign(&url)),
            Action::Unlink(n) => providers::unlink(st, n, &proof).await.map(|()| {
                ask.set(None);
                st.notify(
                    t!("auth-providers-unlinked", provider = isolate(&label)),
                    false,
                );
                methods.restart();
            }),
        };
        match done {
            Ok(()) => {
                *FRESH.write() = String::new();
            }
            Err(e) => error.set(e),
        }
    });
}

/// Begin an action that needs the proof: use the ticket of a fresh provider sign-in when there is one, else ask.
fn begin(c: Ctl, who: &(String, String), has_password: bool, action: Action) {
    let (mut ask, mut error) = (c.ask, c.error);
    error.set(Refused::default());
    let ticket = FRESH();
    if !has_password && !ticket.is_empty() {
        run(
            c,
            who.clone(),
            action,
            proof(String::new(), String::new(), ticket),
        );
    } else {
        ask.set(Some(action));
    }
}

fn proof(password: String, code: String, ticket: String) -> providers::Proof {
    providers::Proof {
        password,
        code,
        ticket,
    }
}

/// Sign in again with a provider the account has, to prove who the person is.
#[component]
fn ConfirmDialog(
    provider: (String, String),
    error: Refused,
    on_close: EventHandler<()>,
) -> Element {
    let st = use_context::<AppState>();
    let mut failed = use_signal(String::new);
    let (id, label) = provider;
    let go = move |_| {
        let id = id.clone();
        spawn(async move {
            match providers::confirm(st, &id).await {
                Ok(url) => location::assign(&url),
                Err(e) => failed.set(e),
            }
        });
    };
    let shown = if failed().is_empty() {
        error.message
    } else {
        failed()
    };
    rsx! {
        Modal { title: t!("auth-providers-confirm-title"), on_close, testid: "provider-confirm",
            div { class: "stack",
                p { style: "margin:0", {t!("auth-providers-confirm-text", provider = isolate(&label))} }
                if !shown.is_empty() {
                    div { class: "auth-error", role: "alert", "data-testid": "provider-confirm-error", "{shown}" }
                }
            }
            div { class: "modal-foot",
                button { class: "btn btn-default", onclick: move |_| on_close.call(()), {t!("common-cancel")} }
                button { class: "btn btn-filled", "data-testid": "provider-confirm-go", onclick: go, {t!("auth-providers-confirm-button", provider = isolate(&label))} }
            }
        }
    }
}

/// The proof asked for the action: a password dialog, or the sign-in with another provider.
#[component]
fn Proving(
    action: Action,
    label: String,
    other: Option<(String, String)>,
    two_factor: bool,
    ask: Signal<Option<Action>>,
    error: Signal<Refused>,
    run_with: EventHandler<(String, String)>,
) -> Element {
    let close = move |()| {
        let mut ask = ask;
        ask.set(None);
    };
    let unlink = matches!(action, Action::Unlink(_));
    match other {
        Some(provider) => rsx! { ConfirmDialog { provider, error: error(), on_close: close } },
        None => rsx! {
            Reauth {
                title: if unlink { t!("auth-providers-unlink-title", provider = isolate(&label)) } else { t!("auth-providers-link-title", provider = isolate(&label)) },
                text: if unlink { t!("auth-providers-unlink-what", provider = isolate(&label)) } else { t!("auth-providers-link-what", provider = isolate(&label)) },
                confirm_label: if unlink { t!("auth-providers-unlink") } else { t!("auth-providers-link", provider = isolate(&label)) },
                two_factor,
                danger: unlink,
                error,
                on_submit: move |p| run_with.call(p),
                on_close: close,
            }
        },
    }
}

#[component]
pub fn ProviderAccount(method: MethodInfo) -> Element {
    let st = use_context::<AppState>();
    let methods = use_resource(move || providers::identities(st));
    let two = use_resource(move || session::two_factor(st));
    let ask = use_signal(|| None::<Action>);
    let error = use_signal(Refused::default);
    let Some(Ok(me)) = methods.read().clone() else {
        return rsx! {};
    };
    let c = Ctl {
        st,
        methods,
        ask,
        error,
    };
    let linked = me
        .providers
        .iter()
        .find(|p| p.provider == method.id)
        .cloned();
    let other = me
        .providers
        .first()
        .map(|p| (p.provider.clone(), p.label.clone()));
    let two_factor = matches!(&*two.read(), Some(Ok(s)) if s.enabled);
    let (id, label, has_password) = (method.id.clone(), method.label.clone(), me.has_password);
    let who = (id.clone(), label.clone());
    let again = who.clone();
    let status = match &linked {
        Some(l) if !l.email.is_empty() => t!("auth-providers-linked-as", email = isolate(&l.email)),
        Some(_) => t!("auth-providers-linked"),
        None => t!("auth-providers-not-linked", provider = isolate(&label)),
    };
    rsx! {
        div { class: "card", "data-testid": "provider-card-{id}",
            h3 { class: "card-title", "{label}" }
            p { class: "dimmed", style: "margin-top:0", "data-testid": "provider-status-{id}", "{status}" }
            div { class: "row end", style: "margin-top:0.75rem",
                if let Some(l) = linked.clone() {
                    button { class: "btn btn-danger", "data-testid": "unlink-{id}", onclick: move |_| begin(c, &who, has_password, Action::Unlink(l.id)), {t!("auth-providers-unlink")} }
                } else {
                    button { class: "btn btn-filled", "data-testid": "link-{id}", onclick: move |_| begin(c, &who, has_password, Action::Link), {t!("auth-providers-link", provider = isolate(&label))} }
                }
            }
        }
        if let Some(action) = ask() {
            Proving {
                action,
                label: label.clone(),
                other: if has_password { None } else { other },
                two_factor,
                ask,
                error,
                run_with: move |(password, code): (String, String)| {
                    run(c, again.clone(), action, proof(password, code, String::new()));
                },
            }
        }
    }
}
