//! The unanswered personal choices of the page, each word on its own (issues #269 and #1243): the theme, the text size, the font, the
//! language and the time zone. The account answers a save with every preference as it
//! was when that save committed, so an answer speaks only for the words its choice named: a quick size click and theme click never put
//! an older value of the other back, and a refused word goes back to what the account holds whatever else is on its way.

mod change;
mod kept;
mod page;
mod saves;
mod wait;

pub use change::Change;
use change::Redraw;
use headla_wire::users::Preferences;
use saves::{Answer, Saves};
pub use wait::{oneshot, Receiver};

/// One thing a person chooses that is shown at once and saved with the account.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    /// The theme, with the custom theme that belongs to it.
    Theme,
    TextSize,
    Font,
    /// The language of the admin (none: the browser's).
    Language,
    /// The time zone of the times (none: the project's, else the browser's).
    TimeZone,
}

impl Word {
    /// Take this word of `from` over into `to`; the other words of `to` stay.
    pub fn copy(self, from: &Preferences, to: &mut Preferences) {
        match self {
            Word::Theme => {
                to.theme = from.theme.clone();
                to.custom_theme = from.custom_theme.clone();
            }
            Word::TextSize => to.text_size = from.text_size.clone(),
            Word::Font => to.font = from.font.clone(),
            Word::Language => to.language = from.language.clone(),
            Word::TimeZone => to.time_zone = from.time_zone.clone(),
        }
    }
}

/// The words a choice named, each with its number among the saves of that word.
pub type Started = Vec<(Word, u64)>;

/// The saves of the page that the account has not answered yet, by word.
#[derive(Default)]
pub struct Choices {
    theme: Saves<Preferences, String>,
    text_size: Saves<Preferences, String>,
    font: Saves<Preferences, String>,
    language: Saves<Preferences, String>,
    time_zone: Saves<Preferences, String>,
}

impl Choices {
    fn saves(&mut self, word: Word) -> &mut Saves<Preferences, String> {
        match word {
            Word::Theme => &mut self.theme,
            Word::TextSize => &mut self.text_size,
            Word::Font => &mut self.font,
            Word::Language => &mut self.language,
            Word::TimeZone => &mut self.time_zone,
        }
    }

    /// The accounts of an earlier session are forgotten: an answer that arrives later never touches the next person's preferences.
    pub fn forget(&mut self) {
        for word in [
            Word::Theme,
            Word::TextSize,
            Word::Font,
            Word::Language,
            Word::TimeZone,
        ] {
            self.saves(word).forget();
        }
    }

    /// A choice that names `words` starts while the page shows `shown`.
    pub fn start(&mut self, words: &[Word], shown: &Preferences) -> Started {
        let number = |w: &Word| (*w, self.saves(*w).start(|| shown.clone()));
        words.iter().map(number).collect()
    }

    /// Has the account answered every choice of `word`?
    pub fn all_answered(&mut self, word: Word) -> bool {
        self.saves(word).all_answered()
    }

    /// The account answered the choice `started`: put what that means for its words on `page`. Returns the refusal to say, if any.
    pub fn answer(
        &mut self,
        started: &Started,
        result: &Result<Preferences, String>,
        page: &mut Preferences,
    ) -> Option<String> {
        let mut refusal = None;
        for (word, n) in started {
            match self.saves(*word).answer(*n, result.clone()) {
                Answer::Show(saved) => word.copy(&saved, page),
                Answer::Revert(before, why) => {
                    word.copy(&before, page);
                    refusal = Some(why);
                }
                Answer::Ignore => {}
            }
        }
        refusal
    }
}

#[cfg(test)]
#[path = "choices_tests.rs"]
mod tests;
