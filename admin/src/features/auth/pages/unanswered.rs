//! In place of the sign-in page when the admin starts and the server cannot say whether an earlier visit left a session (issue #1948): it is
//! busy or could not be reached. The person may well be signed in, so the page asks for no password: it says what went wrong and tries again.

use super::recovery::Frame;
use crate::i18n::t;
use crate::platform::focus;
use dioxus::prelude::*;

/// The id of the button, which has the focus when the page is drawn, also after a try that failed.
const AGAIN: &str = "start-again";

/// What the server or the browser `said`, and the button that asks `again`.
#[component]
pub fn UnansweredPage(said: String, again: EventHandler<()>) -> Element {
    // Once the page is drawn: the button is not in the document yet while it is made.
    use_effect(|| focus::focus(AGAIN));
    rsx! {
        Frame {
            testid: "unanswered-page",
            title: t!("auth-unanswered-title"),
            subtitle: t!("auth-unanswered-text"),
            div { class: "auth-error", role: "alert", "data-testid": "unanswered-error", "{said}" }
            button { id: AGAIN, class: "btn btn-filled btn-block btn-lg", r#type: "button", "data-testid": "unanswered-retry",
                onclick: move |_| again.call(()), {t!("components-not-found-try-again")} }
        }
    }
}
