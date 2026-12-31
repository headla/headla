//! First-run setup: shown instead of the sign-in page while the project has no
//! superuser. It names the project and creates the first superuser, then signs
//! them in. The password rules are the server's (`headla_core::password_policy`), shown
//! as a checklist while typing.

mod rules;

use crate::app::state::AppState;
use crate::components::{icons, Switch, TextField};
use crate::features::auth::api as auth_api;
use crate::features::auth::pages::login::Picture;
use crate::i18n::t;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;

/// Create the project and sign in; on failure show why.
fn submit(
    st: AppState,
    done: EventHandler<()>,
    fields: [Signal<String>; 4],
    breach: Signal<bool>,
    mut error: Signal<String>,
    mut busy: Signal<bool>,
) {
    if busy() {
        return;
    }
    let [project, email, password, confirm] = fields.map(|f| f.peek().clone());
    if let Some(problem) = rules::problem(&project, &email, &password, &confirm) {
        error.set(problem);
        return;
    }
    let breach = *breach.peek();
    busy.set(true);
    error.set(String::new());
    dioxus::core::spawn_forever(async move {
        let made = auth_api::setup::complete(st, &project, &email, &password, breach).await;
        if let Err(msg) = made {
            set_if_alive(busy, false);
            set_if_alive(error, msg);
            return;
        }
        done.call(());
        if let Err(refused) = st.sign_in((&email, &password), None, true).await {
            set_if_alive(busy, false);
            set_if_alive(error, refused.message);
        }
    });
}

/// The password rules, ticked as they are met.
#[component]
fn Checklist(password: String, project: String, email: String) -> Element {
    rsx! {
        ul { class: "auth-policy", "data-testid": "setup-rules",
            for (label, ok) in rules::checks(&password, &project, &email) {
                li { key: "{label}", class: match ok { Some(true) => "ok", Some(false) => "bad", None => "" },
                    "data-ok": match ok { Some(true) => "true", Some(false) => "false", None => "" },
                    // A rule met is a green tick, one broken a red cross, and before anything is typed a plain bullet: marks, not controls
                    // (issue #341: a circle read as a radio button; issue #342: a cross before typing said a rule was broken).
                    {match ok {
                        Some(true) => icons::icon("check", 12),
                        Some(false) => icons::icon("x", 12),
                        None => rsx! { span { class: "rule-dot", "aria-hidden": "true" } },
                    }}
                    "{label}"
                }
            }
        }
    }
}

#[component]
pub fn SetupPage(done: EventHandler<()>) -> Element {
    let st = use_context::<AppState>();
    let project = use_signal(String::new);
    let email = use_signal(String::new);
    let password = use_signal(String::new);
    let confirm = use_signal(String::new);
    let mut breach = use_signal(|| false);
    let mut error = use_signal(String::new);
    let busy = use_signal(|| false);
    let go = move || {
        submit(
            st,
            done,
            [project, email, password, confirm],
            breach,
            error,
            busy,
        )
    };
    // An error is about the form as it was sent: any change takes it away, so it never contradicts the ticked rules.
    let mut edit = move |mut field: Signal<String>, value: String| {
        field.set(value);
        error.set(String::new());
    };
    rsx! {
        div { class: "auth-split", "data-testid": "setup-page",
            section { class: "auth-form-panel",
                div { class: "auth-form",
                    div { class: "auth-brand",
                        {icons::logo_large()}
                        span { "Headla" }
                    }
                    div { onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { go() },
                        h1 { class: "auth-title", {t!("auth-setup-set-up-your-project")} }
                        p { class: "auth-subtitle", {t!("auth-setup-name-it-and-create-first")} }
                        div { class: "stack",
                            TextField { label: t!("common-project-name"), value: project(), placeholder: t!("auth-setup-my-project"), testid: "setup-project", oninput: move |v| edit(project, v) }
                            TextField { label: t!("common-email"), value: email(), kind: "email", placeholder: "you@example.com", testid: "setup-email", oninput: move |v| edit(email, v) }
                            TextField { label: t!("common-password"), value: password(), kind: "password", testid: "setup-password", oninput: move |v| edit(password, v) }
                            Checklist { password: password(), project: project(), email: email() }
                            TextField { label: t!("auth-setup-confirm-password"), value: confirm(), kind: "password", testid: "setup-confirm", oninput: move |v| edit(confirm, v) }
                            // One question, off until answered; the same words as in Settings, Security (issue #1512).
                            // Enter on the switch only turns it on: the key stops here and never reaches the form's submit.
                            div { onkeydown: move |e: KeyboardEvent| e.stop_propagation(),
                                Switch {
                                    label: t!("common-refuse-leaked-passwords"),
                                    description: t!("common-refuse-leaked-passwords-help"),
                                    checked: breach(), testid: "setup-breach-check",
                                    onchange: move |on: bool| {
                                        breach.set(on);
                                        error.set(String::new());
                                    },
                                }
                            }
                            if !error().is_empty() {
                                div { class: "auth-error", role: "alert", "data-testid": "setup-error", "{error}" }
                            }
                            button {
                                class: "btn btn-filled btn-block btn-lg",
                                "data-testid": "setup-submit",
                                disabled: busy(),
                                onclick: move |_| go(),
                                if busy() { span { class: "spinner" } {t!("auth-setup-creating")} } else { {t!("auth-setup-create-project")} }
                            }
                        }
                    }
                }
            }
            Picture { src: None }
        }
    }
}
