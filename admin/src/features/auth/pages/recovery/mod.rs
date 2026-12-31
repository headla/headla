//! The pages anyone can open without signing in: "I forgot my password", the page an
//! emailed link leads to, where an invited or locked-out person chooses a password, and the
//! page that confirms a new email address. All use the split layout of the sign-in page.

mod confirm_email;
mod forgot;
mod link;
mod set_password;

pub use confirm_email::ConfirmEmailPage;
pub use forgot::ForgotPage;
pub use set_password::SetPasswordPage;

use crate::components::icons;
use crate::features::auth::pages::login::Picture;
use dioxus::prelude::*;

/// The page frame: the brand, a title and subtitle, the form, and the picture beside it.
#[component]
pub fn Frame(testid: String, title: String, subtitle: String, children: Element) -> Element {
    rsx! {
        div { class: "auth-split", "data-testid": "{testid}",
            section { class: "auth-form-panel",
                div { class: "auth-form",
                    div { class: "auth-brand",
                        {icons::logo_large()}
                        span { "Headla" }
                    }
                    div {
                        h1 { class: "auth-title", "{title}" }
                        p { class: "auth-subtitle", "{subtitle}" }
                        div { class: "stack", {children} }
                    }
                }
            }
            Picture { src: None }
        }
    }
}
