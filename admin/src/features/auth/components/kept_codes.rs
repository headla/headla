//! The recovery codes on the sign-in page (#889): turning two-factor sign-in on answered them, but renewing the session failed, so
//! the admin signed out before the account page could show them. They are shown here once, until the person says they saved
//! them or signs in. Copy and Download beside "I have saved them" keep them without typing them over.

use crate::app::state::AppState;
use crate::components::icons;
use crate::components::CopyButton;
use crate::i18n::t;
use crate::platform::download::download_text;
use dioxus::prelude::*;

/// The name of the downloaded file.
const FILE: &str = "headla-recovery-codes.txt";

#[component]
pub fn KeptCodes() -> Element {
    let st = use_context::<AppState>();
    let codes = st.kept_codes();
    if codes.is_empty() {
        return rsx! {};
    }
    // One code a line, as the person would keep them.
    let text = codes.iter().map(|c| format!("{c}\n")).collect::<String>();
    let file = text.clone();
    rsx! {
        section { class: "kept-codes", "data-testid": "kept-codes", "aria-labelledby": "kept-codes-title",
            div { class: "alert accent", role: "status",
                div {
                    div { class: "alert-title", id: "kept-codes-title", {t!("auth-kept-codes-title")} }
                    div { {t!("auth-kept-codes-text")} }
                }
            }
            div { class: "code-block recovery-codes", "data-testid": "recovery-codes",
                for c in codes.iter() { div { "data-testid": "recovery-code", "{c}" } }
            }
            div { class: "kept-codes-actions",
                CopyButton { text, testid: "kept-codes-copy" }
                button {
                    class: "btn btn-default btn-sm",
                    r#type: "button",
                    "data-testid": "kept-codes-download",
                    onclick: move |_| download_text(FILE, &file),
                    {icons::icon("download", 16)}
                    span { {t!("auth-kept-codes-download")} }
                }
                button {
                    class: "btn btn-filled btn-sm kept-codes-saved",
                    r#type: "button",
                    "data-testid": "kept-codes-saved",
                    onclick: move |_| st.forget_codes(),
                    {t!("auth-kept-codes-saved")}
                }
            }
        }
    }
}
