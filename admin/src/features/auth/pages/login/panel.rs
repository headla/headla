//! The panel of the sign-in page: the brand, the title and the sign-in methods the server lists (each drawn by the view of the
//! method, `features/auth/methods`). Recovery codes a sign-out took from the account page are shown above the methods (#889). No page for
//! someone signed out names the version (issue #1374).

use crate::components::icons;
use crate::features::auth::components::kept_codes::KeptCodes;
use crate::features::auth::methods::SignInMethods;
use crate::i18n::t;
use dioxus::prelude::*;

#[component]
pub fn SignInPanel() -> Element {
    rsx! {
        section { class: "auth-form-panel", "data-testid": "login-form-panel",
            div { class: "auth-form",
                div { class: "auth-brand",
                    {icons::logo_large()}
                    span { {t!("auth-login-brand")} }
                }
                KeptCodes {}
                div { "data-testid": "login-card",
                    h1 { class: "auth-title", {t!("auth-login-title")} }
                    p { class: "auth-subtitle", {t!("auth-login-subtitle")} }
                    SignInMethods {}
                }
            }
        }
    }
}
