//! What the signed-in person may do (issue #544): read once after sign-in from `GET /users/me/abilities` and again whenever the data
//! model is read again. Pages, links and buttons ask [`AppState::may`] and are left out for a person who lacks what they need. It only
//! spares people controls that would fail: the server refuses every call that is not allowed on its own.

use super::AppState;
use crate::features::access::api as access_api;
use crate::i18n::{isolate, t};
use crate::router::Need;
use dioxus::prelude::*;
use headla_wire::access_abilities::Abilities;

/// The outcome of reading the abilities: what the person may do, or that it could not be read and nothing was read before.
#[derive(Clone, Debug, PartialEq)]
pub enum AbilitiesRead {
    Known(Abilities),
    /// The read failed (network, server): nothing is known, so no page is called closed; the shell offers to read again.
    Failed,
}

/// The order of the reads of the abilities. Reads overlap (every change to the data model reads them again, so does the retry button),
/// and their answers can arrive out of order: each read gets a number, and an answer older than the last one applied is dropped, so an
/// old answer never puts back privileges a newer one replaced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReadOrder {
    asked: u64,
    applied: u64,
}

impl ReadOrder {
    /// The number of a read that starts now.
    pub fn ask(&mut self) -> u64 {
        self.asked += 1;
        self.asked
    }

    /// How many reads were started.
    #[cfg(test)]
    pub fn asked(&self) -> u64 {
        self.asked
    }

    /// May the answer of read `n` be applied? Yes only when it is newer than the last one applied; it then becomes that one.
    pub fn take(&mut self, n: u64) -> bool {
        let newer = n > self.applied;
        if newer {
            self.applied = n;
        }
        newer
    }

    /// Sign-out: no read still in flight is applied, so the privileges of the person who left never come back.
    pub fn forget(&mut self) {
        self.applied = self.asked;
    }
}

/// What the shell draws in place of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    /// The page itself: the person has what it needs.
    Page,
    /// The no-access screen: the abilities are known and the need is not among them.
    NoAccess,
    /// The abilities could not be read: an error with a way to read them again, never the no-access screen.
    Failed,
    /// The abilities are still being read.
    Waiting,
}

/// The gate of a page from whether its need is met (`may`) and what the read of the abilities gave (none: not read yet).
pub fn gate(may: bool, read: Option<&AbilitiesRead>) -> Gate {
    match (may, read) {
        (true, _) => Gate::Page,
        (false, Some(AbilitiesRead::Known(_))) => Gate::NoAccess,
        (false, Some(AbilitiesRead::Failed)) => Gate::Failed,
        (false, None) => Gate::Waiting,
    }
}

/// Is it known that the person is no administrator? An unknown is never called closed (#544), so an unread or failed read says no.
fn known_below_administrator(read: Option<&AbilitiesRead>) -> bool {
    matches!(read, Some(AbilitiesRead::Known(a)) if !a.superuser)
}

impl AppState {
    /// Is the person known to be no administrator? Then what only an administrator changes (issue #1850) is drawn to be read.
    pub fn below_administrator(&self) -> bool {
        known_below_administrator(self.abilities.read().as_ref())
    }

    /// Does the person have what `need` asks for? A need of nothing is always met; any other is not met until the abilities are read.
    pub fn may(&self, need: &Need) -> bool {
        match need {
            Need::Anyone => true,
            Need::Grant(..) => {
                matches!(&*self.abilities.read(), Some(AbilitiesRead::Known(a)) if a.meets(need))
            }
        }
    }

    /// May the person use `privilege` on `on` (a collection, or a system resource such as `headla:users`)?
    pub fn may_on(&self, on: &str, privilege: &'static str) -> bool {
        self.may(&Need::on(on, privilege))
    }

    /// What to draw for a page that needs `need`.
    pub fn gate(&self, need: &Need) -> Gate {
        gate(self.may(need), self.abilities.read().as_ref())
    }

    /// Read the abilities again. When they cannot be read the last ones read stay; with none read yet they are marked failed (the shell
    /// then offers to read again, it does not call pages closed). Either way the person is told why. An answer that arrives after a newer
    /// one was applied is dropped ([`ReadOrder`]).
    pub async fn reload_abilities(mut self) {
        let n = self.abilities_order.write().ask();
        self.finish_abilities_read(n).await;
    }

    /// Start a read of the abilities now and let it finish in the background (after a change on the Roles page). The read is
    /// numbered at once, so it supersedes every older one.
    pub fn reload_abilities_soon(mut self) {
        let n = self.abilities_order.write().ask();
        spawn(self.finish_abilities_read(n));
    }

    /// How many reads of the abilities were started.
    #[cfg(test)]
    pub fn abilities_reads_asked(&self) -> u64 {
        self.abilities_order.peek().asked()
    }

    async fn finish_abilities_read(mut self, n: u64) {
        let answer = access_api::abilities(self).await;
        if !self.abilities_order.write().take(n) {
            return;
        }
        match answer {
            Ok(a) => self.abilities.set(Some(AbilitiesRead::Known(a))),
            Err(e) => {
                if !matches!(&*self.abilities.peek(), Some(AbilitiesRead::Known(_))) {
                    self.abilities.set(Some(AbilitiesRead::Failed));
                }
                self.notify(
                    t!(
                        "state-abilities-could-not-load",
                        e = isolate(&e.to_string())
                    ),
                    true,
                );
            }
        }
    }

    /// The most entries one answer of the server holds, which it says with the abilities. While those are not read, or could not be, they
    /// are asked for here, for this answer only (issue #1656). None when the server does not say.
    pub async fn most_entries(self) -> Option<usize> {
        let known = match &*self.abilities.peek() {
            Some(AbilitiesRead::Known(a)) => Some(a.max_limit),
            Some(AbilitiesRead::Failed) | None => None,
        };
        let most = match known {
            Some(most) => most,
            None => access_api::abilities(self).await.ok()?.max_limit,
        };
        usize::try_from(most).ok().filter(|n| *n > 0)
    }

    /// Forget the abilities at sign-out, with every read still in flight.
    pub fn forget_abilities(mut self) {
        self.abilities_order.write().forget();
        self.abilities.set(None);
    }

    /// Forget a failed read and read again (the button of the error screen), the same way a change on the Roles page does.
    pub fn retry_abilities(mut self) {
        self.abilities.set(None);
        self.reload_abilities_soon();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review of #544: a failed read must not call every page closed; only known abilities do.
    #[test]
    fn a_failed_read_offers_to_read_again_and_never_shows_no_access() {
        let known = AbilitiesRead::Known(Abilities::default());
        assert_eq!(gate(true, None), Gate::Page);
        assert_eq!(gate(true, Some(&AbilitiesRead::Failed)), Gate::Page);
        assert_eq!(gate(false, None), Gate::Waiting);
        assert_eq!(gate(false, Some(&AbilitiesRead::Failed)), Gate::Failed);
        assert_eq!(gate(false, Some(&known)), Gate::NoAccess);
        // The same for what only an administrator changes (issue #1850).
        let administrator = AbilitiesRead::Known(Abilities {
            superuser: true,
            ..Abilities::default()
        });
        for open in [None, Some(&AbilitiesRead::Failed), Some(&administrator)] {
            assert!(!known_below_administrator(open), "{open:?}");
        }
        assert!(known_below_administrator(Some(&known)));
    }

    /// Review of #544: reads overlap (every model action reads the abilities again, and so does the retry button). The closest test is
    /// the one above, which checks what a read gives; this one checks which answers may be applied at all, so it is a test of its own.
    #[test]
    fn an_answer_older_than_the_last_one_applied_is_dropped() {
        let mut order = ReadOrder::default();
        let first = order.ask();
        let second = order.ask();
        let third = order.ask();
        assert!(order.take(second), "the newest answer so far is applied");
        assert!(
            !order.take(first),
            "an older answer arriving later is dropped"
        );
        assert!(!order.take(second), "the same answer is not applied twice");
        assert!(order.take(third), "a newer answer is applied");
        let before_sign_out = order.ask();
        order.forget();
        assert!(
            !order.take(before_sign_out),
            "after sign-out no read in flight is applied"
        );
        let after = order.ask();
        assert!(order.take(after), "the read of the next sign-in is applied");
    }

    // The closest test is `reload_or_say_reads_the_abilities_again_on_success` (`features/access/pages/roles/actions_tests.rs`); it cannot
    // be extended, because it covers the actions of the roles page, and this the retry button of the error screen (issue #727).
    #[test]
    fn the_retry_button_forgets_the_failed_read_and_starts_a_new_one_at_once() {
        AppState::in_test_scope(|mut st| {
            st.abilities.set(Some(AbilitiesRead::Failed));
            st.retry_abilities();
            assert_eq!(*st.abilities.peek(), None);
            assert_eq!(
                st.abilities_reads_asked(),
                1,
                "the read is numbered when it starts"
            );
        });
    }
}
