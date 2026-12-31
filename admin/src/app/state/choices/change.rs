//! The personal choices that are saved in the background, and the one place that saves them (issue #1243). Every save of the
//! signed-in person's preferences from the state goes through [`Change::save`], and only [`super::page`] calls it, after the
//! choice has a number in the tracker: an arch rule refuses a `users_api::save_*` call anywhere else in `app/state`.

use super::Word;
use crate::app::state::AppState;
use crate::features::users::api as users_api;
use headla_wire::users::{Preferences, PreferencesChange, ReadingChange};

/// What the person chose.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    /// A theme, and the custom theme with it when it changes (`Some(null)` removes it).
    Theme(PreferencesChange),
    /// The size of the text, the font, or both.
    Reading(ReadingChange),
    /// A language tag (none: the browser's).
    Language(Option<String>),
    /// A time zone (none: the project's, else the browser's).
    Zone(Option<String>),
}

impl Change {
    /// The words this choice speaks for.
    pub fn words(&self) -> Vec<Word> {
        match self {
            Change::Theme(_) => vec![Word::Theme],
            Change::Reading(r) => [(Word::TextSize, &r.text_size), (Word::Font, &r.font)]
                .into_iter()
                .filter(|(_, named)| named.is_some())
                .map(|(word, _)| word)
                .collect(),
            Change::Language(_) => vec![Word::Language],
            Change::Zone(_) => vec![Word::TimeZone],
        }
    }

    /// Put this choice on the preferences of the page.
    pub fn edit(&self, page: &mut Preferences) {
        match self {
            Change::Theme(t) => {
                page.theme = t.theme.clone();
                if let Some(custom) = &t.custom_theme {
                    page.custom_theme = custom.clone();
                }
            }
            Change::Reading(r) => {
                if let Some(size) = &r.text_size {
                    page.text_size = size.clone();
                }
                if let Some(font) = &r.font {
                    page.font = font.clone();
                }
            }
            Change::Language(tag) => page.language = tag.clone(),
            Change::Zone(zone) => page.time_zone = zone.clone(),
        }
    }

    /// Save this choice with the account; the answer holds every preference as it was when the save committed.
    pub async fn save(&self, st: AppState) -> Result<Preferences, String> {
        match self {
            Change::Theme(t) => users_api::save_preferences(st, t).await,
            Change::Reading(r) => users_api::save_reading(st, r).await,
            Change::Language(tag) => users_api::save_language(st, tag.as_deref()).await,
            Change::Zone(zone) => users_api::save_time_zone(st, zone.as_deref()).await,
        }
    }
}

/// What the page draws again for a choice: only the parts of the words it named, so a zone or language choice never draws the saved
/// theme over a draft that the theme editor shows (issue #1243).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Redraw {
    pub theme: bool,
    pub reading: bool,
    pub language: bool,
    pub zone: bool,
}

impl Redraw {
    /// The parts that these words change.
    pub fn of(words: &[Word]) -> Redraw {
        let has = |w: Word| words.contains(&w);
        Redraw {
            theme: has(Word::Theme),
            reading: has(Word::TextSize) || has(Word::Font),
            language: has(Word::Language),
            zone: has(Word::TimeZone),
        }
    }
}
