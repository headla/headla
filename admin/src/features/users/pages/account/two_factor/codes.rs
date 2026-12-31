//! The recovery codes, shown once after turning two-factor sign-in on or making new ones.

use super::Phase;
use crate::app::state::AppState;
use crate::features::auth::finish_two_factor_offer;
use crate::i18n::t;
use dioxus::prelude::*;

#[component]
pub fn RecoveryCodes(codes: Vec<String>, phase: Signal<Phase>) -> Element {
    let st = use_context::<AppState>();
    let mut phase = phase;
    let saved = move |_| {
        phase.set(Phase::Idle);
        // The offer to require two-factor sign-in of administrators (#1513) goes on now that this person has it.
        dioxus::core::spawn_forever(async move {
            finish_two_factor_offer(st).await;
        });
        // A person who had to set this up now gets the rest of the admin.
        if st.two_factor_pending() {
            spawn(async move {
                if let Err(e) = st.load_all().await {
                    st.notify(e.message, true);
                }
            });
        }
    };
    rsx! {
        div { class: "alert accent", "data-testid": "two-factor-on",
            div {
                div { class: "alert-title", {t!("users-account-two-factor-sign-in-is-2")} }
                div { {t!("users-account-save-these-recovery-codes-somewhere")} }
            }
        }
        div { class: "code-block recovery-codes", "data-testid": "recovery-codes",
            for c in codes.iter() { div { "data-testid": "recovery-code", "{c}" } }
        }
        div { class: "row", style: "margin-top:0.75rem",
            button { class: "btn btn-filled", "data-testid": "codes-saved", onclick: saved, {t!("users-account-i-have-saved-them")} }
        }
    }
}
