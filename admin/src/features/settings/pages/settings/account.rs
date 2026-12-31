//! The sign-in providers card (a link to their own page).

use crate::app::state::AppState;
use crate::features::auth;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;

/// The sign-in providers live on their own page.
#[component]
pub fn ProvidersCard() -> Element {
    let st = use_context::<AppState>();
    rsx! {
        div { class: "setting-row", "data-testid": "providers-card",
            span { class: "label", {t!("auth-providers-title")} }
            p { class: "description", {t!("settings-settings-providers-text")} }
            button { class: "btn btn-default", "data-testid": "open-providers", onclick: move |_| st.navigate(Route::Auth(auth::Route::Providers)), {t!("settings-settings-providers-open")} }
        }
    }
}
