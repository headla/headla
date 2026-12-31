//! The language of the admin (issue #21): the language of the browser until the person chooses one, then theirs (saved with the account,
//! so it follows them to every browser). A change is shown at once: the whole screen is drawn again in the new language.

use super::choices::Change;
use super::AppState;
use crate::i18n;
use crate::platform::language;
use dioxus::prelude::*;

/// The language to start in, before anyone is signed in: the one kept from the last visit, else the browser's.
pub fn first() -> String {
    let tag = i18n::set_language(&language::saved().unwrap_or_else(language::browser));
    language::apply(&tag, i18n::languages::is_rtl(&tag));
    tag
}

impl AppState {
    /// Write the admin in the language that best fits `wanted` now (nothing is saved).
    pub fn show_language(mut self, wanted: &str) {
        let tag = i18n::set_language(wanted);
        language::apply(&tag, i18n::languages::is_rtl(&tag));
        if *self.language.peek() != tag {
            self.language.set(tag);
        }
    }

    /// The language of the person who just signed in: the one they chose, else the browser's.
    pub fn follow_account_language(self, chosen: Option<&str>) {
        crate::api::follow_chosen_language(chosen);
        match chosen {
            Some(tag) => self.show_language(tag),
            None => self.show_language(&language::browser()),
        }
    }

    /// Choose a language (None: the language of the browser): shown at once, saved with the account through the tracker (the last
    /// choice wins; a refusal is said and the language the account holds comes back, issue #1243).
    pub fn choose_language(self, tag: Option<String>) {
        self.choose(Change::Language(tag));
    }
}
