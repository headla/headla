//! What the form of a person holds while they are added or changed, and how it goes on when the stored person changes under it.

use super::rows::draft_of;
use dioxus::prelude::*;
use headla_wire::users::User;

/// The user being added or edited.
#[derive(Clone, PartialEq, Default)]
pub struct UserDraft {
    pub id: Option<String>,
    pub email: String,
    pub first: String,
    pub last: String,
    pub password: String,
    pub roles: Vec<String>,
    /// The person the form was filled from, which a save compares it with; none for a new person.
    pub stored: Option<User>,
    pub status: String,
    /// A new user: send an invite email instead of setting a password.
    pub invite: bool,
    /// The fields of a person who exists that the signed-in person may not read (issue #1142): not in the form, and never saved.
    pub hidden: Vec<&'static str>,
}

/// The field as edited (`mine`), or as stored `now` when it is still what the form started from.
fn edited(mine: &str, was: &str, now: String) -> String {
    if mine == was {
        now
    } else {
        mine.to_string()
    }
}

/// The roles stored `now` with what was ticked and unticked between `was` and `mine`: a role somebody else gave or took away stays so.
fn edited_roles(mine: &[String], was: &[String], now: &[String]) -> Vec<String> {
    let unticked = |r: &String| was.contains(r) && !mine.contains(r);
    let ticked = |r: &String| !was.contains(r) && !now.contains(r);
    let kept = now.iter().filter(|r| !unticked(r));
    kept.chain(mine.iter().filter(|r| ticked(r)))
        .cloned()
        .collect()
}

impl UserDraft {
    /// May the signed-in person not read `field` of this person?
    pub fn hides(&self, field: &str) -> bool {
        self.hidden.contains(&field)
    }

    /// The draft once the person is stored as `now` (issue #1257): what was edited since `was` stays, and every other field shows what is
    /// stored, so the next save never sends an old value of a field nobody touched here. Another person starts a new draft.
    pub fn over(&self, was: &UserDraft, now: &User) -> UserDraft {
        let fresh = draft_of(now);
        if self.id != fresh.id {
            return fresh;
        }
        UserDraft {
            email: edited(&self.email, &was.email, fresh.email),
            first: edited(&self.first, &was.first, fresh.first),
            last: edited(&self.last, &was.last, fresh.last),
            password: edited(&self.password, &was.password, fresh.password),
            roles: edited_roles(&self.roles, &was.roles, &fresh.roles),
            status: edited(&self.status, &was.status, fresh.status),
            ..fresh
        }
    }

    /// The draft after the page read the person again as `now`; none when nothing changed since the form was filled.
    pub fn read_again(&self, now: &User) -> Option<UserDraft> {
        let was = self.stored.as_ref();
        (was != Some(now)).then(|| self.over(&was.map(draft_of).unwrap_or_default(), now))
    }
}

/// The page reads the person again after a save; the form then shows what somebody else changed meanwhile, and keeps what was edited in it
/// (issue #1257).
pub fn use_follow_stored(mut draft: Signal<Option<UserDraft>>, user: Option<User>) {
    use_effect(use_reactive!(|(user,)| {
        let now = user.as_ref();
        let next = now.and_then(|u| draft.peek().as_ref().and_then(|d| d.read_again(u)));
        if next.is_some() {
            draft.set(next);
        }
    }));
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
