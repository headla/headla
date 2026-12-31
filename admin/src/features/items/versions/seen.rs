//! What the person has seen of the draft of an item (issues #1853, #1936): the draft they have had before them on its page, and what a newer one, saved
//! by somebody else, may hold that they have not. Until that was loaded into the form, no publish, now or set for a time, is for it.

use crate::i18n::t;
use headla_wire::versions::{Draft, SavedDraft};
use serde_json::Value;

/// What somebody else did to a draft, as far as it can be told. The order is what is said when both happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// The person is shown the same fields and values as before, and the draft holds or held some that they may not read.
    Hidden,
    /// The draft was saved again: a field they are shown has another value, came or went, or nothing says what else it was.
    Shown,
}

impl Change {
    /// What the person has to do before a publish, and why.
    pub fn text(self) -> String {
        match self {
            Change::Hidden => t!("items-draft-changed-hidden"),
            Change::Shown => t!("items-draft-changed"),
        }
    }
}

/// The newest draft the person has had before them (version 0: the item had none), and what somebody else had changed in it when they saved it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seen {
    draft: Draft,
    changed: Option<Change>,
}

impl Seen {
    /// The person has all of `draft` before them, or knows that there is none.
    pub fn of(draft: Option<Draft>) -> Seen {
        Seen {
            draft: draft.unwrap_or_default(),
            changed: None,
        }
    }

    /// The draft to show when the server answered `found`: a read that began before the last save of the person has an older one than they know.
    pub fn newest(&self, found: Draft) -> Draft {
        if found.version < self.draft.version {
            self.draft.clone()
        } else {
            found
        }
    }

    /// What of the draft `now` the person has not seen; None when they have seen it all.
    pub fn change(&self, now: &Draft) -> Option<Change> {
        if now.version <= self.draft.version {
            return self.changed;
        }
        let what = difference(&self.draft, now, &[]);
        self.changed.max(what.or(Some(Change::Shown)))
    }

    /// The same once the person saved the fields `sent`, which the server answered with `saved`. What they put in themselves, with what their presets
    /// filled in, is seen; what somebody else saved between the draft they knew and this save is not.
    pub fn after_save(&self, sent: &Value, saved: &SavedDraft) -> Seen {
        let sent = sent.as_object().into_iter().flatten().map(|(key, _)| key);
        let own: Vec<&String> = sent.chain(&saved.presets).collect();
        let changed = match saved.previous_version {
            None => None,
            Some(before) if before == self.draft.version => self.changed,
            Some(_) => self
                .changed
                .max(difference(&self.draft, &saved.draft, &own)),
        };
        Seen {
            draft: saved.draft.clone(),
            changed,
        }
    }
}

/// How the draft `now` differs from `before` in the fields that are not the person's `own`.
fn difference(before: &Draft, now: &Draft, own: &[&String]) -> Option<Change> {
    let fields = |d: &Draft| d.data.as_object().cloned().unwrap_or_default();
    let (old, new) = (fields(before), fields(now));
    let mut others = old
        .keys()
        .chain(new.keys())
        .filter(|key| !own.contains(key));
    if others.any(|key| old.get(key) != new.get(key)) {
        Some(Change::Shown)
    } else {
        (before.hidden || now.hidden).then_some(Change::Hidden)
    }
}

#[cfg(test)]
#[path = "seen_tests.rs"]
mod tests;
