//! The way a component says something aloud without knowing the app state: the app shell provides an
//! [`Announcer`] (backed by the shared announcer), a component asks for it. Without one (a unit test, a
//! preview) nothing is said.

use dioxus::prelude::*;

/// Says a text in the page's live region; `true` is assertive (an error), `false` polite.
#[derive(Clone, Copy)]
pub struct Announcer(Callback<(String, bool)>);

impl Announcer {
    pub fn new(say: Callback<(String, bool)>) -> Self {
        Self(say)
    }

    pub fn say(self, text: String, error: bool) {
        self.0.call((text, error));
    }
}

/// Marks a place that says its own refusals: the fields under it do not say theirs. A separate marker, so the real [`Announcer`]
/// stays reachable by a dialog under that place that says its own refusals (the reset of two-factor on a person's page).
#[derive(Clone, Copy)]
struct Silenced;

/// Say a field's error aloud, once, assertively, each time it changes to a new non-empty text.
pub fn use_announce_error(error: String) {
    let announcer =
        try_use_context::<Announcer>().filter(|_| try_use_context::<Silenced>().is_none());
    use_effect(use_reactive!(|error| {
        if let (Some(a), false) = (announcer, error.is_empty()) {
            a.say(error, true);
        }
    }));
}

/// Say each refusal of a server reply aloud, once, assertively: `refusal` reads the signal that the reply is written to and gives its sentence.
/// A signal tells its readers at every write, so a second identical refusal is said again, and nothing else (a changed prop, a field that
/// shows the old error again) says it. The fields under the caller are silenced, as the sentence is said here; a nested caller still says its own.
pub fn use_announce_refusals(refusal: impl Fn() -> String + 'static) {
    let announcer = try_use_context::<Announcer>();
    use_context_provider(|| Silenced);
    use_effect(move || {
        let text = refusal();
        if let (Some(a), false) = (announcer, text.is_empty()) {
            a.say(text, true);
        }
    });
}
