//! The button of a provider on the sign-in page (issue #127): "Continue with Google". It asks the server to start the flow and goes to
//! the provider's address. Nothing about the person is held here: the server ties the flow to this browser with a cookie.

use super::method_view::MethodInfo;
use crate::api::panel_refusal;
use crate::features::auth::api::providers;
use crate::i18n::{isolate, t};
use crate::platform::location;
use dioxus::prelude::*;

#[component]
pub fn ProviderSignIn(method: MethodInfo, demo: bool) -> Element {
    let mut busy = use_signal(|| false);
    let mut error = use_signal(String::new);
    let id = method.id.clone();
    let go = move |_| {
        if demo || busy() {
            return;
        }
        busy.set(true);
        error.set(String::new());
        panel_refusal::clear();
        let id = id.clone();
        spawn(async move {
            match providers::start(&id, true).await {
                Ok(url) => location::assign(&url),
                Err(e) => {
                    error.set(e);
                    busy.set(false);
                }
            }
        });
    };
    rsx! {
        button {
            class: "btn btn-default btn-block btn-lg provider-button",
            r#type: "button",
            "data-testid": "sign-in-with-{method.id}",
            disabled: busy(),
            "aria-busy": if busy() { "true" } else { "false" },
            onclick: go,
            if busy() {
                span { class: "spinner" }
            } else {
                {crate::components::icons::icon(&method.icon, 18)}
            }
            {t!("auth-providers-continue-with", provider = isolate(&method.label))}
        }
        if !error().is_empty() {
            div { class: "auth-error", role: "alert", "data-testid": "provider-error", "{error}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::fake;
    use crate::components::press_then;
    use crate::features::auth::components::provider_return::reason;
    use serde_json::json;

    /// The sign-in page's reason and the button, as `SignInMethods` draws them.
    fn page() -> Element {
        use_hook(panel_refusal::mark);
        let method = MethodInfo {
            id: "google".into(),
            label: "Google".into(),
            ..MethodInfo::password()
        };
        rsx! {
            if let Some(code) = panel_refusal::WHY() { p { {reason(&code)} } }
            ProviderSignIn { method, demo: false }
        }
    }

    /// The closest test is `the_sign_in_page_has_one_reason_and_a_new_sign_in_forgets_it` (`panel_refusal.rs`); it cannot be extended,
    /// because it signs in with a password through the state, and this presses the button of a provider, whose start is refused so the
    /// page stays (issue #1334).
    #[test]
    fn a_provider_sign_in_forgets_the_earlier_reason_and_shows_only_its_own_error() {
        fake::asked();
        fake::answer(409, json!({"code": "CONFLICT", "detail": "Google is off."}));
        let after = press_then(page, 0, || panel_refusal::WHY.read().clone());
        let asked: Vec<_> = fake::asked().into_iter().map(|a| a.path).collect();
        assert_eq!(asked, ["/auth/google/start"]);
        let Some((drawn, why)) = after else {
            panic!("the button answers a click");
        };
        assert_eq!(why, None, "the earlier reason is gone");
        assert!(drawn.says("Google is off."), "{:?}", drawn.texts);
        assert!(!drawn.says(&panel_refusal::message()), "{:?}", drawn.texts);
    }
}
