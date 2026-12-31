//! Your account: change the email address and the password, two-factor sign-in and the devices
//! you are signed in on. A person whose role requires two-factor sign-in lands here until it is set up.

mod appearance;
mod email;
mod language;
mod sessions;
mod time_zone;
mod two_factor;

use crate::app::state::AppState;
use crate::components::PageHead;
use crate::features::auth;
use crate::i18n::t;
use dioxus::prelude::*;

pub use sessions::SessionsCard;

#[component]
pub fn AccountPage() -> Element {
    let st = use_context::<AppState>();
    let pending = st.two_factor_pending();
    rsx! {
        PageHead { icon: "circle-user", title: t!("common-your-account"), subtitle: t!("users-account-your-email-address-password-two") }
        if pending {
            div { class: "alert orange", "data-testid": "two-factor-required",
                div {
                    div { class: "alert-title", {t!("users-account-two-factor-sign-in-is")} }
                    div { {t!("users-account-role-of-yours-requires-code")} }
                }
            }
        }
        div { class: "stack", "data-testid": "account-page",
            // The cards in the order of the page's description (issue #341): the sign-in (email, password and the other ways, two-factor),
            // then the look, the language and the time zone, then the devices.
            if pending {
                two_factor::TwoFactorCard {}
            } else {
                email::EmailCard {}
                auth::AccountMethods {}
                two_factor::TwoFactorCard {}
                appearance::AppearanceCard {}
                language::LanguageCard {}
                time_zone::TimeZoneCard {}
                SessionsCard { user: None }
            }
        }
    }
}
