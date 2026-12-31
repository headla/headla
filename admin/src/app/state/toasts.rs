//! Messages to the person: toasts in the corner and status messages that are only announced. A message said once only
//! ("Saved. Sign in again.", said by the call and by the page that made it) is not shown twice while it is on screen; every
//! other message is shown each time it is said, so a second failure with the same text still gives feedback.

use super::AppState;
use crate::components::Toast;
use dioxus::prelude::*;

/// How a message is said.
#[derive(Clone, Copy)]
struct Kind {
    shown: bool,
    once: bool,
}

impl AppState {
    /// Tell the person something: a toast in the corner that the shared announcer also says
    /// aloud (WCAG 2.2 SC 4.1.3). An error is assertive, anything else polite.
    pub fn notify(self, text: impl Into<String>, error: bool) {
        self.message(
            text.into(),
            error,
            Kind {
                shown: true,
                once: false,
            },
        );
    }

    /// Tell the person something that more than one part of the admin may say about the same event ("Saved. Sign in again.": the
    /// call that signs out says it, and so may the page that made the call): while it is on screen, the same text is not shown again.
    pub fn notify_once(self, text: impl Into<String>, error: bool) {
        self.message(
            text.into(),
            error,
            Kind {
                shown: true,
                once: true,
            },
        );
    }

    /// A status message that has no toast ("Copied", "3 items selected"): it is only announced,
    /// politely, or assertively for an error, by the same announcer as the toasts.
    pub fn announce(self, text: impl Into<String>, error: bool) {
        self.message(
            text.into(),
            error,
            Kind {
                shown: false,
                once: false,
            },
        );
    }

    /// A message said once only, like [`AppState::notify_once`], that the page already shows in its own words (the notice above
    /// the recovery codes of the sign-in page, #889): it is only announced, and the same text is not shown as a card meanwhile.
    pub fn announce_once(self, text: impl Into<String>, error: bool) {
        self.message(
            text.into(),
            error,
            Kind {
                shown: false,
                once: true,
            },
        );
    }

    /// Take a message away before its time (its close button).
    pub fn dismiss(self, id: u64) {
        let mut toasts = self.toasts;
        toasts.write().retain(|t| t.id != id);
    }

    fn message(mut self, text: String, error: bool, Kind { shown, once }: Kind) {
        if self.toasts.peek().iter().any(|t| t.once && t.text == text) {
            return;
        }
        let id = *self.next_toast.peek() + 1;
        self.next_toast.set(id);
        // A success said twice ("Author saved" of two saves) is one card with a new time; it is announced again (issue #1740).
        if shown && !error {
            let mut toasts = self.toasts.write();
            toasts.retain(|t| t.error || !t.shown || t.text != text);
        }
        self.toasts.write().push(Toast {
            id,
            text,
            error,
            shown,
            once,
        });
        let mut toasts = self.toasts;
        dioxus::core::spawn_forever(async move {
            gloo_timers::future::TimeoutFuture::new(if error { 6000 } else { 3500 }).await;
            toasts.write().retain(|t| t.id != id);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The (text, error) of every toast on screen.
    fn on_screen(st: AppState) -> Vec<(String, bool)> {
        let toasts = st.toasts.peek();
        toasts.iter().map(|t| (t.text.clone(), t.error)).collect()
    }

    // The closest test is `an_ended_session_signs_out_and_the_sign_in_page_says_the_change_was_saved` (`api/after_save.rs`); it
    // cannot be extended, because it checks the sign-out a renewing call leads to, and this checks the rule for every message.
    #[test]
    fn a_second_failure_with_the_same_text_is_shown_again() {
        let shown = AppState::in_test_scope(|st| {
            st.notify("Network error: offline", true);
            st.notify("Network error: offline", true);
            on_screen(st)
        });
        let once = ("Network error: offline".to_string(), true);
        assert_eq!(shown, [once.clone(), once]);
    }

    // Closest test: the one above; a failure said twice is two cards, a success one (issue #1740).
    #[test]
    fn a_second_success_with_the_same_text_takes_the_place_of_the_first() {
        AppState::in_test_scope(|st| {
            st.notify("Author saved", false);
            st.notify("Author saved", true);
            st.announce("Author saved", false);
            st.notify("Copied", false);
            let first = st.toasts.peek()[0].id;
            st.notify("Author saved", false);
            let toasts = st.toasts.peek();
            let now: Vec<_> = toasts
                .iter()
                .map(|t| (t.text.as_str(), t.error, t.shown))
                .collect();
            let want = [
                ("Author saved", true, true),
                ("Author saved", false, false),
                ("Copied", false, true),
                ("Author saved", false, true),
            ];
            assert_eq!(now, want);
            let last = toasts.last().map(|t| t.id);
            assert_ne!(last, Some(first), "a new message, so it is announced again");
        });
    }

    #[test]
    fn a_message_said_once_is_not_shown_again_while_it_is_on_screen() {
        let shown = AppState::in_test_scope(|st| {
            st.notify_once("Saved. Sign in again.", true);
            st.notify("Saved. Sign in again.", true);
            st.notify_once("Saved. Sign in again.", true);
            st.notify("Network error: offline", true);
            on_screen(st)
        });
        let want = [
            ("Saved. Sign in again.", true),
            ("Network error: offline", true),
        ];
        assert_eq!(shown, want.map(|(t, e)| (t.to_string(), e)));
    }

    #[test]
    fn a_message_said_once_is_shown_again_after_it_left_the_screen() {
        let shown = AppState::in_test_scope(|st| {
            st.notify_once("Saved. Sign in again.", true);
            let first = st.toasts.peek()[0].id;
            st.dismiss(first);
            st.notify("Saved. Sign in again.", true);
            on_screen(st)
        });
        assert_eq!(shown, [("Saved. Sign in again.".to_string(), true)]);
    }
}
