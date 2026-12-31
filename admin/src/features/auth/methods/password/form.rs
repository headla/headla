//! The password form of the sign-in page: email, password, "Keep me signed in", inline error, loading button, and the code of
//! the second step when the account has one.

use super::inputs::{EmailInput, PasswordInput};
use crate::api::panel_refusal;
use crate::app::state::AppState;
use crate::components::{Checkbox, CodeField};
use crate::features::auth;
use crate::i18n::t;
use crate::router::Route;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;

/// The form's values: email, password, "keep me signed in" and the code of the second step.
#[derive(Clone, Copy)]
struct Fields {
    email: Signal<String>,
    password: Signal<String>,
    keep: Signal<bool>,
    code: Signal<String>,
    /// The password was right and a code is asked for.
    second: Signal<bool>,
    error: Signal<String>,
    /// What was typed is wrong or missing, so the boxes are marked. Not for a person who is refused although the password is right.
    wrong: Signal<bool>,
    busy: Signal<bool>,
}

impl Fields {
    /// Empty boxes ("keep me signed in" off: a longer sign-in is a choice); call it from the component, it makes the signals.
    fn new() -> Fields {
        Fields {
            email: use_signal(String::new),
            password: use_signal(String::new),
            keep: use_signal(|| false),
            code: use_signal(String::new),
            second: use_signal(|| false),
            error: use_signal(String::new),
            wrong: use_signal(|| false),
            busy: use_signal(|| false),
        }
    }
}

/// Sign in; on failure show why (on success this page goes away).
fn submit(st: AppState, f: Fields) {
    let Fields {
        email,
        password,
        keep,
        code,
        second,
        mut error,
        mut wrong,
        mut busy,
    } = f;
    if busy() {
        return;
    }
    // A new sign-in: why the last one was refused is no longer said above the form.
    panel_refusal::clear();
    wrong.set(true);
    if email().trim().is_empty() || password().is_empty() {
        error.set(t!("auth-login-error-missing-fields"));
        return;
    }
    if second() && code().trim().is_empty() {
        error.set(t!("auth-login-error-missing-code"));
        return;
    }
    busy.set(true);
    error.set(String::new());
    dioxus::core::spawn_forever(async move {
        let (e, p, k) = (email.peek().clone(), password.peek().clone(), *keep.peek());
        let otp = code.peek().clone();
        let otp = (*second.peek()).then_some(otp.as_str());
        match st.sign_in((&e, &p), otp, k).await {
            // A code is needed: show its box (this page goes away on success).
            Ok(false) => {
                set_if_alive(second, true);
                set_if_alive(busy, false);
            }
            Ok(true) => {}
            Err(refused) => {
                set_if_alive(busy, false);
                // The server's own words: one message for every wrong sign-in, or how
                // long to wait after too many tries.
                set_if_alive(wrong, panel_refusal::typed_wrong(&refused.code));
                set_if_alive(error, refused.message);
            }
        }
    });
}

#[component]
fn SubmitButton(busy: bool, demo: bool, onclick: EventHandler<()>) -> Element {
    rsx! {
        button {
            class: "btn btn-filled btn-block btn-lg",
            "data-testid": "login-submit",
            disabled: busy || demo,
            "aria-busy": if busy { "true" } else { "false" },
            onclick: move |_| onclick.call(()),
            if busy {
                span { class: "spinner" }
                {t!("auth-login-submitting")}
            } else {
                {t!("auth-login-submit")}
            }
        }
    }
}

/// The second step: the code of the authenticator app (six boxes, paste a whole code), or a
/// recovery code.
#[component]
fn OtpInput(value: Signal<String>, invalid: bool) -> Element {
    let mut value = value;
    rsx! {
        CodeField {
            label: t!("auth-login-otp-label"),
            description: t!("auth-login-otp-description"),
            value: value(),
            recovery: true,
            testid: "login-otp",
            invalid,
            onchange: move |v: String| value.set(v),
        }
    }
}

#[component]
fn KeepBox(keep: Signal<bool>) -> Element {
    let mut keep = keep;
    rsx! {
        Checkbox { label: t!("auth-login-keep-signed-in"), checked: keep(), testid: "remember-me", onchange: move |on: bool| keep.set(on) }
    }
}

#[component]
fn ForgotLink() -> Element {
    let st = use_context::<AppState>();
    rsx! {
        a {
            class: "auth-link",
            href: "/admin/forgot-password",
            "data-testid": "forgot-link",
            onclick: move |e| {
                e.prevent_default();
                st.navigate(Route::Auth(auth::Route::ForgotPassword));
            },
            {t!("auth-login-forgot-link")}
        }
    }
}

/// The form of the password method. `demo`: drawn for the components gallery, it looks the same and sends nothing.
#[component]
pub fn PasswordSignIn(demo: bool) -> Element {
    let st = use_context::<AppState>();
    let f = Fields::new();
    let Fields {
        email,
        password,
        keep,
        code,
        second,
        error,
        wrong,
        busy,
    } = f;
    let go = move || {
        if !demo {
            submit(st, f)
        }
    };
    let failed = !error().is_empty();
    let invalid = failed && wrong();
    rsx! {
        div {
            class: "stack",
            "data-testid": "password-sign-in",
            onkeydown: move |e: KeyboardEvent| if e.key() == Key::Enter { go() },
            EmailInput { value: email, invalid }
            PasswordInput { value: password, invalid }
            if second() {
                OtpInput { value: code, invalid }
            }
            if failed {
                div { class: "auth-error", role: "alert", "data-testid": "login-error", "{error}" }
            }
            ForgotLink {}
            KeepBox { keep }
            SubmitButton { busy: busy(), demo, onclick: move |_| go() }
        }
    }
}
