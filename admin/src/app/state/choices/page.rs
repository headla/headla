//! A personal choice on the page: shown at once, saved with the account in the background, and settled by the tracker (issues #269,
//! #418 and #1243), and kept in the browser until then (issue #1804). The last choice of a word wins
//! whatever order the answers come in, and a refusal puts back what the account holds.

use super::kept::Kept;
use super::wait::{hand_over, oneshot, Settled};
use super::{Change, Choices, Redraw, Word};
use crate::app::state::zone::follow_zone_of;
use crate::app::state::{prefs, AppState};
use crate::platform::time::now_ms;
use dioxus::prelude::*;
use headla_wire::users::{Me, Preferences};
use std::cell::RefCell;

thread_local! {
    /// The choices of this page that the account has not answered yet.
    static CHOICES: RefCell<Choices> = RefCell::default();
}

/// The name of the choices kept for the next page (see [`prefs::key_of`]).
const KEPT: &str = "choices";

/// A choice that is shown and on its way to the account.
pub struct Begun {
    change: Change,
    started: super::Started,
}

impl AppState {
    /// The person of this page is known: draw the admin as they chose it (this also keeps the copies for the next first paint) and let
    /// the screen show them. A choice the account had not answered when the page before was left is newer than the account's, so it is
    /// shown and saved again (issue #1804); a refusal goes back to what the account holds.
    pub(in crate::app::state) fn show_person(mut self, me: Me) {
        let kept: Option<Kept> = prefs::load(&prefs::key_of(&me.user.id, KEPT));
        let unanswered = kept.map_or_else(Vec::new, |k| k.changes(now_ms()));
        let mut shown = me.preferences.clone();
        unanswered.iter().for_each(|change| change.edit(&mut shown));
        crate::theme::apply(&crate::theme::from_wire(&shown));
        crate::theme::apply_reading(&crate::theme::reading_of(&shown));
        self.follow_account_language(shown.language.as_deref());
        follow_zone_of(shown.time_zone.as_deref());
        self.me.set(Some(me));
        // They stay kept from the moment they were chosen: a reload does not make them young again.
        for change in unanswered {
            self.save_later(self.show(change));
        }
    }

    /// The person chose `change` now: keep it for the next page and show it. None when nobody is signed in.
    pub(super) fn begin(self, change: Change) -> Option<Begun> {
        self.keep(|kept| kept.choose(&change, now_ms()));
        self.show(change)
    }

    /// Show `change` on the page at once and give it its number. None when nobody is signed in.
    fn show(self, change: Change) -> Option<Begun> {
        let mut page = self.shown_preferences()?;
        let started = CHOICES.with_borrow_mut(|c| c.start(&change.words(), &page));
        change.edit(&mut page);
        self.show_preferences(page, &change.words());
        Some(Begun { change, started })
    }

    /// Save a begun choice and settle its answer on the page. Returns the answer to the save itself, and the refusal to say: only the
    /// refusal of the latest choice of a word is one.
    pub(super) async fn settle(self, begun: Begun) -> Settled {
        let result = begun.change.save(self).await;
        let before = self.shown_preferences();
        let mut page = before.clone().unwrap_or_default();
        let refusal = CHOICES.with_borrow_mut(|c| c.answer(&begun.started, &result, &mut page));
        self.keep(|kept| {
            for word in begun.change.words() {
                if CHOICES.with_borrow_mut(|c| c.all_answered(word)) {
                    kept.answered(word);
                }
            }
        });
        // Nothing is drawn again when the answer changes nothing, or when the person signed out meanwhile.
        if before.is_some_and(|b| b != page) {
            self.show_preferences(page, &begun.change.words());
        }
        (result.map(|_| ()), refusal)
    }

    /// Change what is kept for the next page of the signed-in person. With nothing left to keep, nothing stays in the browser.
    fn keep(self, change: impl FnOnce(&mut Kept)) {
        if self.me.peek().is_none() {
            return;
        }
        let key = prefs::key(self, KEPT);
        let mut kept: Kept = prefs::load(&key).unwrap_or_default();
        change(&mut kept);
        if kept.is_empty() {
            prefs::forget(&key);
        } else {
            prefs::save(&key, &kept);
        }
    }

    /// Forget the choices on their way (sign-out), while the person who made them is still known.
    pub(in crate::app::state) fn forget_choices(self) {
        CHOICES.with_borrow_mut(Choices::forget);
        self.keep(|kept| *kept = Kept::default());
    }

    /// Choose something personal: it is shown at once and saved after, and a refusal is said while the page goes back to what the
    /// account holds.
    pub fn choose(self, change: Change) {
        self.save_later(self.begin(change));
    }

    /// Save a begun choice in the background and say its refusal.
    fn save_later(self, begun: Option<Begun>) {
        let Some(begun) = begun else {
            return;
        };
        dioxus::core::spawn_forever(async move {
            if let (_, Some(why)) = self.settle(begun).await {
                self.notify(why, true);
            }
        });
    }

    /// Like [`AppState::choose`], for a caller that waits for the answer and says its own refusal itself (the custom theme editor).
    /// The save is settled in a task of its own, so a caller that leaves meanwhile never strands the tracker.
    pub async fn choose_and_wait(self, change: Change) -> Result<(), String> {
        let Some(begun) = self.begin(change) else {
            return Err(String::new());
        };
        let (sender, answer) = oneshot();
        dioxus::core::spawn_forever(async move {
            let settled = self.settle(begun).await;
            if let Some(why) = hand_over(settled, sender) {
                self.notify(why, true);
            }
        });
        answer.await.unwrap_or_else(|| Err(String::new()))
    }

    /// The preferences on the page, when someone is signed in.
    pub(in crate::app::state) fn shown_preferences(self) -> Option<Preferences> {
        self.me.peek().as_ref().map(|m| m.preferences.clone())
    }

    /// Put these preferences on the page and keep them as the person's. Only the parts of `words` are drawn again.
    pub(in crate::app::state) fn show_preferences(
        mut self,
        preferences: Preferences,
        words: &[Word],
    ) {
        let redraw = Redraw::of(words);
        if redraw.theme {
            crate::theme::apply(&crate::theme::from_wire(&preferences));
        }
        if redraw.reading {
            crate::theme::apply_reading(&crate::theme::reading_of(&preferences));
        }
        let language = preferences.language.clone();
        let mut me = self.me.peek().clone();
        if let Some(m) = me.as_mut() {
            m.preferences = preferences;
        }
        self.me.set(me);
        // A language choice is always followed: the page may be in another language than the account holds.
        if redraw.language {
            self.follow_account_language(language.as_deref());
        }
        if redraw.zone {
            self.follow_zone();
        }
    }
}

/// The page was reloaded: what it held in memory is gone.
#[cfg(test)]
pub(super) fn new_page() {
    CHOICES.set(Choices::default());
}

/// The account refuses the first choice of `word` on this page: the refusal to say, and the theme that comes back.
#[cfg(test)]
pub(super) fn refuse_first(word: Word, why: &str) -> (Option<String>, String) {
    let mut page = Preferences::default();
    page.theme.clear();
    let said = CHOICES.with_borrow_mut(|c| c.answer(&vec![(word, 1)], &Err(why.into()), &mut page));
    (said, page.theme)
}
