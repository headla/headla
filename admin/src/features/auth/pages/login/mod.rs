//! Sign-in: a form panel (~40%) beside a full-height picture. The picture and
//! its side come from the public appearance settings; without a custom one,
//! Headla's own space panel is shown. Below 900px only the form is shown, centred.

mod panel;

use crate::features::settings::api as settings_api;
use dioxus::prelude::*;
use panel::SignInPanel;

/// The panel beside the form: the picture the project chose, or Headla's own space panel (navy, a few stars and the
/// logo, drawn by the stylesheet).
#[component]
pub fn Picture(src: Option<String>) -> Element {
    rsx! {
        div { class: "auth-picture-panel", "aria-hidden": "true", "data-testid": "login-picture-panel",
            match src {
                Some(src) => rsx! {
                    img { class: "auth-picture", src: "{src}", alt: "", "data-testid": "login-picture", "data-custom": "true" }
                },
                None => rsx! {
                    div { class: "auth-art", "data-testid": "login-art", div { class: "auth-art-logo", "data-ambient": "true", "data-testid": "login-art-logo" } }
                },
            }
        }
    }
}

#[component]
pub fn Login() -> Element {
    let appearance = use_resource(settings_api::appearance);
    // No form before the appearance has come (issue #375): it says the side of the picture, and a form drawn first jumped across
    // the page when it came, under the pointer of a person (or a test) about to click into it. A request that
    // fails or does not answer within a few seconds gives the default look (issue #1165).
    let Some(look) = appearance.read().clone() else {
        return rsx! { div { class: "auth-split", "aria-busy": "true", "data-testid": "login-loading" } };
    };
    let picture = look.signin_image_url.flatten().filter(|s| !s.is_empty());
    let left = look.signin_image_side.as_deref() == Some("left");
    rsx! {
        div {
            class: if left { "auth-split picture-left" } else { "auth-split" },
            "data-testid": "login-page",
            SignInPanel {}
            Picture { src: picture }
        }
    }
}
