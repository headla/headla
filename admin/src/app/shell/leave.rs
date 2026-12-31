//! The question "Discard your changes?" (issue #255), asked when the person goes somewhere else while the page holds changes that are not
//! saved, and the browser's own question when the tab closes. Both follow `AppState::unsaved`.

use crate::app::state::AppState;
use crate::components::Confirm;
use crate::i18n::t;
use crate::platform::unload;
use dioxus::prelude::*;

#[component]
pub fn LeaveGuard() -> Element {
    let st = use_context::<AppState>();
    use_effect(move || unload::ask_before_leaving(*st.unsaved.read()));
    use_drop(|| unload::ask_before_leaving(false));
    if st.leaving.read().is_none() {
        return rsx! {};
    }
    rsx! {
        Confirm { title: t!("shell-leave-discard-your-changes"), text: t!("shell-leave-your-changes-are-not-saved"),
            confirm_label: t!("shell-leave-discard"), on_confirm: move |_| st.discard(), on_close: move |_| st.keep_editing() }
    }
}
