//! The order of theme saves (issue #418). A choice is shown at once and saved after; the person may choose again before the account
//! answers. Each choice gets a number, and only the answer to the latest one changes the page: its saved theme is shown, or, when
//! it is refused, the theme the account holds comes back once every earlier save has answered (answers can arrive out of order).

/// What to do with the answer to a save.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer<P, E> {
    /// The latest choice was saved: show what the account kept.
    Show(P),
    /// The latest choice was refused: show this theme again and say why.
    Revert(P, E),
    /// A later choice is on the page: leave it.
    Ignore,
}

/// The saves of the theme choices of one page.
#[derive(Debug)]
pub struct Saves<P, E> {
    latest: u64,
    /// Numbers up to this one belong to an earlier session.
    floor: u64,
    pending: u64,
    confirmed: Option<P>,
    refused: Option<E>,
}

impl<P, E> Default for Saves<P, E> {
    fn default() -> Self {
        Saves {
            latest: 0,
            floor: 0,
            pending: 0,
            confirmed: None,
            refused: None,
        }
    }
}

impl<P: Clone, E> Saves<P, E> {
    /// A choice starts: its number. `shown` is the theme on the page; it is what the account holds when no save is on its way. A
    /// refusal still waiting for earlier saves is dropped: the new choice is on the page now.
    pub fn start(&mut self, shown: impl FnOnce() -> P) -> u64 {
        if self.pending == 0 {
            self.confirmed = Some(shown());
        }
        self.refused = None;
        self.pending += 1;
        self.latest += 1;
        self.latest
    }

    /// Forget every save on its way: their answers are ignored when they come.
    pub fn forget(&mut self) {
        self.floor = self.latest;
        self.pending = 0;
        self.confirmed = None;
        self.refused = None;
    }

    /// Is no save on its way?
    pub fn all_answered(&self) -> bool {
        self.pending == 0
    }

    /// The account answered the choice numbered `n`. A refusal of the latest choice waits until every earlier save has answered:
    /// the account then holds what the last of them saved (or what it held before), and that theme comes back with the refusal.
    pub fn answer(&mut self, n: u64, result: Result<P, E>) -> Answer<P, E> {
        if n <= self.floor {
            return Answer::Ignore;
        }
        self.pending = self.pending.saturating_sub(1);
        let latest = n == self.latest;
        match result {
            Ok(saved) if latest => {
                self.confirmed = Some(saved.clone());
                Answer::Show(saved)
            }
            Ok(saved) => {
                self.confirmed = Some(saved);
                self.revert_when_settled()
            }
            Err(e) if latest => {
                self.refused = Some(e);
                self.revert_when_settled()
            }
            Err(_) => self.revert_when_settled(),
        }
    }

    /// The refusal of the latest choice, once no earlier save is on its way.
    fn revert_when_settled(&mut self) -> Answer<P, E> {
        if self.pending > 0 {
            return Answer::Ignore;
        }
        match (self.refused.take(), self.confirmed.clone()) {
            (Some(e), Some(before)) => Answer::Revert(before, e),
            _ => Answer::Ignore,
        }
    }
}

#[cfg(test)]
#[path = "saves_tests.rs"]
mod tests;
