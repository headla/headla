//! The choices the account has not answered yet, kept in the browser for the next page (issue #1804). A choice is shown before it is
//! saved, so a page reloaded at once can ask the account before the save has reached it, and would show the older choice until the
//! page after it. The next page shows what is kept here instead and saves it again.

use super::{Change, Word};
use headla_wire::users::{PreferencesChange, ReadingChange};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How long a choice is kept (milliseconds), each from its own moment: longer than a save takes on a busy server, and too short for a tab that was closed to
/// bring an old choice back over one made in another browser meanwhile.
const KEPT_FOR_MS: f64 = 60_000.0;

/// One choice and its own moment, so a later choice of another word never makes it young again.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Chosen<T> {
    /// When it was chosen (milliseconds since 1970).
    at: f64,
    /// `null` is a choice too: no custom theme, the browser's language or zone.
    choice: T,
}

/// The unanswered choices of one person, by word. A word without a choice is left out.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    #[serde(skip_serializing_if = "Option::is_none")]
    theme: Option<Chosen<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    custom_theme: Option<Chosen<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text_size: Option<Chosen<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    font: Option<Chosen<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<Chosen<Option<String>>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    time_zone: Option<Chosen<Option<String>>>,
}

/// `kept`, unless it is too old at `now` or the clock went back behind it.
fn young<T>(kept: Option<Chosen<T>>, now: f64) -> Option<Chosen<T>> {
    kept.filter(|k| (0.0..=KEPT_FOR_MS).contains(&(now - k.at)))
}

/// What was chosen, without its moment.
fn choice<T>(kept: Option<Chosen<T>>) -> Option<T> {
    kept.map(|k| k.choice)
}

impl Kept {
    /// The choices that are not too old at `now`.
    fn young(self, now: f64) -> Kept {
        Kept {
            theme: young(self.theme, now),
            custom_theme: young(self.custom_theme, now),
            text_size: young(self.text_size, now),
            font: young(self.font, now),
            language: young(self.language, now),
            time_zone: young(self.time_zone, now),
        }
    }

    /// Keep `change`, chosen at `now`: it replaces the earlier choices of the same words.
    pub fn choose(&mut self, change: &Change, now: f64) {
        fn chosen<T>(choice: T, at: f64) -> Option<Chosen<T>> {
            Some(Chosen { at, choice })
        }
        let kept = std::mem::take(self).young(now);
        *self = match change.clone() {
            Change::Theme(t) => Kept {
                theme: chosen(t.theme, now),
                custom_theme: t.custom_theme.map_or(kept.custom_theme, |c| chosen(c, now)),
                ..kept
            },
            Change::Reading(r) => Kept {
                text_size: r.text_size.map_or(kept.text_size, |s| chosen(s, now)),
                font: r.font.map_or(kept.font, |f| chosen(f, now)),
                ..kept
            },
            Change::Language(tag) => Kept {
                language: chosen(tag, now),
                ..kept
            },
            Change::Zone(zone) => Kept {
                time_zone: chosen(zone, now),
                ..kept
            },
        };
    }

    /// The account answered every choice of `word`.
    pub fn answered(&mut self, word: Word) {
        match word {
            Word::Theme => (self.theme, self.custom_theme) = (None, None),
            Word::TextSize => self.text_size = None,
            Word::Font => self.font = None,
            Word::Language => self.language = None,
            Word::TimeZone => self.time_zone = None,
        }
    }

    /// Is every choice answered?
    pub fn is_empty(&self) -> bool {
        *self == Kept::default()
    }

    /// The choices to show and to save again on a page opened at `now`.
    pub fn changes(self, now: f64) -> Vec<Change> {
        let kept = self.young(now);
        let custom_theme = choice(kept.custom_theme);
        let theme = choice(kept.theme).map(|theme| PreferencesChange {
            theme,
            custom_theme,
        });
        let reading = ReadingChange {
            text_size: choice(kept.text_size),
            font: choice(kept.font),
        };
        let reading = (reading != ReadingChange::default()).then_some(reading);
        [
            theme.map(Change::Theme),
            reading.map(Change::Reading),
            choice(kept.language).map(Change::Language),
            choice(kept.time_zone).map(Change::Zone),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
