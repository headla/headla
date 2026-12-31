//! The theme of the signed-in person: read from the profile, put on the page, and saved when they choose another. The choice follows
//! them to every browser (it is stored with their account); a copy in local storage gives the right first paint.

use super::choices::Change;
use super::AppState;
use crate::theme;
use dioxus::prelude::*;
use headla_core::users::reading::{percent, Reading};
use headla_core::users::theme::{Choice, CustomTheme, Preferences};
use headla_wire::users::{PreferencesChange, ReadingChange};
use serde_json::Value;

impl AppState {
    /// The theme preferences of the signed-in person (the system's, until they chose).
    pub fn preferences(self) -> Preferences {
        let me = self.me.read();
        me.as_ref()
            .map_or_else(Preferences::default, |m| theme::from_wire(&m.preferences))
    }

    /// Save a choice, and a custom theme with it (`Some(None)` removes the theme they had, `None` keeps it), then show it at once:
    /// the page changes without a reload. The answer is the account's: a refusal is returned, and the page goes back to what the
    /// account holds (issue #1243).
    pub async fn save_theme(
        self,
        choice: Choice,
        custom: Option<Option<&CustomTheme>>,
    ) -> Result<(), String> {
        let body = PreferencesChange {
            theme: choice.id().to_string(),
            custom_theme: custom.map(|c| c.map_or(Value::Null, CustomTheme::export)),
        };
        self.choose_and_wait(Change::Theme(body)).await
    }

    /// Choose a theme from a menu: it is shown at once (the page, the menu and the account page; issue #418), then saved with the
    /// account. Only the answer to the latest choice of a word changes that word on the page (see
    /// [`super::choices`]): a refusal of it is said and the theme the account last confirmed comes back.
    pub fn choose_theme(self, choice: Choice) {
        let body = PreferencesChange {
            theme: choice.id().to_string(),
            custom_theme: None,
        };
        self.choose(Change::Theme(body));
    }

    /// The size of the text and the font of the signed-in person (the defaults, until they chose).
    pub fn reading(self) -> Reading {
        let me = self.me.read();
        me.as_ref()
            .map_or_else(Reading::default, |m| theme::reading_of(&m.preferences))
    }

    /// Choose the size of the text or the font (a word left out stays): it is shown at once, then saved with the account, and a
    /// refusal brings back what the account holds (issue #269), as for the theme.
    pub fn choose_reading(self, text_size: Option<&str>, font: Option<&str>) {
        let body = ReadingChange {
            text_size: text_size.map(String::from),
            font: font.map(String::from),
        };
        self.choose(Change::Reading(body));
    }

    /// How large the text is, in percent of the default size.
    pub fn text_percent(self) -> u32 {
        percent(&self.reading().text_size).unwrap_or(100)
    }
}
