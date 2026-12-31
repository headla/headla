//! The corner toasts and the live regions of the app: reads the messages the state keeps and hands them to the `Notifications` component.
//! A component of its own, so that a new message draws only this and not the whole screen.

use crate::app::state::AppState;
use crate::components::Notifications;
use dioxus::prelude::*;

#[component]
pub fn AppNotifications() -> Element {
    let st = use_context::<AppState>();
    let toasts = st.toasts.read().clone();
    rsx! {
        Notifications { toasts, on_dismiss: move |id| st.dismiss(id) }
    }
}
