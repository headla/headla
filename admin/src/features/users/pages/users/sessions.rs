//! The Sessions tab of a user page: where this person is signed in, with a way to sign each
//! device out (or all of them), and a reset of their two-factor sign-in for a lost device. A person who may only read users sees the
//! sessions without those buttons. The reset asks the administrator for their password (or a code) again (issue #564), and it is
//! not offered on the administrator's own page: their own second factor is turned off on their account page.

use crate::api::Refused;
use crate::app::state::AppState;
use crate::components::LockableButton;
use crate::features::auth::Reauth;
use crate::features::users::api as users_api;
use crate::features::users::pages::account::SessionsCard;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// Send the reset with the administrator's proof; the dialog closes when it worked and shows the refusal when it did not.
fn reset(
    st: AppState,
    id: String,
    proof: (String, String),
    (mut asking, mut error): (Signal<bool>, Signal<Refused>),
) {
    spawn(async move {
        match users_api::reset_two_factor(st, &id, (&proof.0, &proof.1)).await {
            Ok(()) => {
                asking.set(false);
                error.set(Refused::default());
                st.notify(t!("users-users-two-factor-sign-in-is"), false);
                st.bump();
            }
            Err(e) => error.set(e),
        }
    });
}

#[component]
pub fn SessionsTab(
    user: Option<String>,
    manage: bool,
    /// The role of the person the viewer has no right to: it closes the reset of two-factor sign-in (issue #1193).
    missing: Option<String>,
) -> Element {
    let st = use_context::<AppState>();
    let mut asking = use_signal(|| false);
    let mut error = use_signal(Refused::default);
    let Some(id) = user else {
        return rsx! { div { class: "empty", {t!("users-users-new-user-has-no-sessions")} } };
    };
    let me = st.me.read();
    let own = me.as_ref().is_some_and(|m| m.user.id == id);
    let two_factor = me.as_ref().is_some_and(|m| m.two_factor);
    drop(me);
    let reset_id = id.clone();
    let why = missing.map(|role| {
        t!(
            "users-sign-in-needs-reset",
            role = isolate(&role),
            area = t!("common-roles-permissions")
        )
    });
    rsx! {
        div { "data-testid": "user-sessions",
            SessionsCard { user: Some(id), bare: true, read_only: !manage }
        }
        // Signing a device out and the reset of two-factor sign-in need `update` on users (issue #546).
        if manage && !own {
            div { class: "action-note", style: "margin-top:1.5rem",
                div { class: "dimmed small", {t!("users-users-lost-their-device-turn-off")} }
                LockableButton { label: t!("users-users-reset-two-factor-sign-in"), testid: "reset-two-factor", why, onclick: move |()| asking.set(true) }
            }
        }
        if asking() {
            Reauth {
                title: t!("users-users-reset-two-factor-sign-in-2"),
                text: t!("users-users-their-authenticator-and-recovery-codes"),
                confirm_label: t!("common-reset"),
                two_factor,
                error,
                on_submit: move |proof| reset(st, reset_id.clone(), proof, (asking, error)),
                on_close: move |_| { asking.set(false); error.set(Refused::default()); },
            }
        }
    }
}
