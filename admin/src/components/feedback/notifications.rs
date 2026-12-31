//! The shared announcer: every notification of the admin (a toast, a status message such as
//! "Copied") goes through `AppState::notify` or `AppState::announce`, which keep the [`Toast`]s the app hands to [`Notifications`], and appears here, in one of two
//! live regions that are in the page from the start, so the first message is announced too (WCAG 2.2
//! SC 4.1.3 Status Messages; ARIA22 and ARIA19; WAI-ARIA `status` and `alert`):
//!
//! * `role="status"` with `aria-live="polite"`: success and information, said when the screen reader
//!   is idle;
//! * `role="alert"` with `aria-live="assertive"`: errors only, said at once.
//!
//! Only what is added is announced (`aria-atomic="false"`, `aria-relevant="additions"`), so a second
//! toast does not read the first again. The regions hold the words only, visually hidden; a toast is also drawn in the corner as a
//! [`Notification`] card, in a stack outside the regions, so its close button is in the tab order and its name is never announced as
//! part of the message. A message stays 3.5 seconds, an error 6, unless its close button takes it away first.

use super::notification::Notification;
use dioxus::prelude::*;

/// One message: a toast in the corner, or a status message that is only announced.
#[derive(Clone, PartialEq, Debug)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub error: bool,
    /// Drawn in the corner (a toast), or only announced to assistive technology (a status
    /// message such as "Copied").
    pub shown: bool,
    /// Said once only: the same text again is dropped while this toast is on screen.
    pub once: bool,
}

/// The messages of the app, as the app keeps them (`toasts`), and what a close button does (`on_dismiss` gets the id).
#[component]
pub fn Notifications(toasts: Vec<Toast>, on_dismiss: EventHandler<u64>) -> Element {
    let all = toasts;
    // Cards in the order of the regions: information first, then errors.
    let cards: Vec<_> = all
        .iter()
        .filter(|t| t.shown && !t.error)
        .chain(all.iter().filter(|t| t.shown && t.error))
        .cloned()
        .collect();
    rsx! {
        div { class: "notifications", "data-testid": "notifications",
            div { class: "toasts",
                for t in cards {
                    Card { key: "{t.id}", id: t.id, text: t.text.clone(), error: t.error, on_dismiss }
                }
            }
            div {
                class: "live",
                role: "status",
                "aria-live": "polite",
                "aria-atomic": "false",
                "aria-relevant": "additions",
                "data-testid": "live-polite",
                for t in all.iter().filter(|t| !t.error) {
                    div { key: "{t.id}", class: "sr-only", "data-testid": "announcement", "{t.text}" }
                }
            }
            div {
                class: "live",
                role: "alert",
                "aria-live": "assertive",
                "aria-atomic": "false",
                "aria-relevant": "additions",
                "data-testid": "live-assertive",
                for t in all.iter().filter(|t| t.error) {
                    div { key: "{t.id}", class: "sr-only", "data-testid": "announcement", "{t.text}" }
                }
            }
        }
    }
}

/// The card of one toast in the corner; its words are said by a live region.
#[component]
fn Card(id: u64, text: String, error: bool, on_dismiss: EventHandler<u64>) -> Element {
    rsx! {
        Notification {
            text,
            error,
            announced: true,
            testid: if error { "toast-error".to_string() } else { "toast".to_string() },
            on_close: move |_| on_dismiss.call(id),
        }
    }
}

#[cfg(test)]
#[path = "notifications_tests.rs"]
mod tests;
