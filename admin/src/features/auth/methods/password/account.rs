//! Change your password: the current one is asked for, every other session is signed out.

use crate::i18n::t;
use crate::app::state::AppState;
use crate::components::TextField;
use crate::features::auth::api as auth_api;
use dioxus::prelude::*;

/// What is wrong with the three boxes, if anything.
pub fn problem(current: &str, new: &str, again: &str, min: usize) -> Option<String> {
    if current.is_empty() {
        Some(t!("auth-password-enter-your-current-password"))
    } else if new.chars().count() < min {
        Some(t!("auth-password-use-at-least-characters", min = min))
    } else if new != again {
        Some(t!("auth-password-two-new-passwords-don-t"))
    } else {
        None
    }
}

/// What is wrong with the two boxes of a password that is added (no current password to ask for), if anything.
pub fn problem_new(new: &str, again: &str, min: usize) -> Option<String> {
    if new.chars().count() < min {
        Some(t!("auth-password-use-at-least-characters", min = min))
    } else if new != again {
        Some(t!("auth-password-two-new-passwords-don-t"))
    } else {
        None
    }
}

/// The shortest password this person may choose now: the server tells in `/users/me` (15 without
/// two-factor sign-in, 12 with it); 15 until it has.
pub fn min_length(st: AppState) -> usize {
    st.me
        .read()
        .as_ref()
        .and_then(|m| usize::try_from(m.password_min_length).ok())
        .filter(|n| *n > 0)
        .unwrap_or(15)
}

/// Change the password; this session stays signed in.
fn change(st: AppState, boxes: (Signal<String>, Signal<String>, Signal<String>)) {
    let (mut current, mut new, mut again) = boxes;
    if let Some(p) = problem(&current(), &new(), &again(), min_length(st)) {
        return st.notify(p, true);
    }
    spawn(async move {
        let (old, fresh) = (current.peek().clone(), new.peek().clone());
        match auth_api::session::change_password(st, &old, &fresh).await {
            Ok(()) => {
                for b in [&mut current, &mut new, &mut again] {
                    b.set(String::new());
                }
                st.notify(
                    t!("auth-password-password-changed-your-other-sessions"),
                    false,
                );
                st.bump();
            }
            Err(e) => st.notify(e, true),
        }
    });
}

/// The password card: changing the password, or, for an account a provider made that has none, adding one.
#[component]
pub fn PasswordCard() -> Element {
    let st = use_context::<AppState>();
    let mut methods = use_resource(move || auth_api::providers::identities(st));
    let without = match &*methods.read() {
        Some(Ok(m)) if !m.has_password => Some(m.providers.first().map(|p| (p.provider.clone(), p.label.clone()))),
        _ => None,
    };
    match without {
        Some(provider) => rsx! { super::add::AddPasswordCard { provider, on_added: move |()| methods.restart() } },
        None => rsx! { ChangePasswordCard {} },
    }
}

#[component]
fn ChangePasswordCard() -> Element {
    let st = use_context::<AppState>();
    let mut current = use_signal(String::new);
    let mut new = use_signal(String::new);
    let mut again = use_signal(String::new);
    let min = min_length(st);
    // On a phone "Change password" is as wide as the two buttons of the two-factor card (issue #1061); the mark follows the window.
    let wide = crate::platform::media::use_min_width(601);
    rsx! {
        div { class: "card", "data-testid": "password-card",
            h3 { class: "card-title", {t!("common-password")} }
            p { class: "dimmed", style: "margin-top:0", {t!("auth-password-changing-it-signs-out-every")} }
            div { class: "grid-2",
                TextField { label: t!("auth-password-current-password"), value: current(), kind: "password", testid: "current-password", oninput: move |v| current.set(v) }
                div { class: "grid-spacer" }
                TextField { label: t!("common-new-password"), value: new(), kind: "password", testid: "account-new-password", oninput: move |v| new.set(v) }
                TextField { label: t!("auth-password-repeat-new-password"), value: again(), kind: "password", testid: "account-repeat-password", oninput: move |v| again.set(v) }
            }
            p { class: "dimmed", style: "margin:0.5rem 0 0", "data-testid": "password-rule",
                {t!("auth-password-at-least-characters-and-not", min = min)}
            }
            div { class: "row end card-actions",
                button { class: "btn btn-filled", "data-testid": "change-password", "data-same-width": (!*wide.read()).then_some("account-wide"), onclick: move |_| change(st, (current, new, again)), {t!("auth-password-change-password")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boxes_are_checked_before_anything_is_sent() {
        assert_eq!(
            problem("", "long enough pass", "long enough pass", 15).as_deref(),
            Some("Enter your current password.")
        );
        assert_eq!(
            problem("old", "short", "short", 15).as_deref(),
            Some("Use at least 15 characters.")
        );
        assert_eq!(
            problem("old", "twelve chars!", "twelve chars!", 12),
            None,
            "twelve is enough with two-factor sign-in"
        );
        assert_eq!(
            problem("old", "long enough pass", "another one pass", 15).as_deref(),
            Some("The two new passwords don't match.")
        );
        assert_eq!(
            problem("old", "long enough pass", "long enough pass", 15),
            None
        );
    }
}
