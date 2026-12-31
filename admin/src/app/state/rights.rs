//! What the signed-in person may do with one collection or system resource (`articles`, `headla:roles`), read from the abilities the
//! server gave (`GET /users/me/abilities`). The content pages (issue #545) and the pages of roles, users, API tokens and the data model
//! (issue #546) ask it which controls to draw: a person who may only read gets no create, change or delete control, and a short notice.
//! Hiding is for clarity; the server still refuses.
//! While the abilities are unread or their read failed nothing is known, and an unknown is never called closed (#544): every control
//! stays and no notice is shown; the server answers each call.

use crate::app::state::{AbilitiesRead, AppState};
use dioxus::prelude::*;
use headla_wire::items::ItemRights;
use std::future::Future;

/// The rights of the person on the items of one collection, or on one system resource.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rights {
    /// May add items (`insert`).
    pub create: bool,
    /// May change items (`update`): save, discard, restore a version.
    pub change: bool,
    /// May delete items (`delete`).
    pub delete: bool,
}

impl Rights {
    /// The rights from `may`, which answers whether the person holds a privilege on the collection.
    pub fn from(may: impl Fn(&'static str) -> bool) -> Rights {
        Rights {
            create: may("insert"),
            change: may("update"),
            delete: may("delete"),
        }
    }

    /// The rights on the collection `on` from what the read of the abilities gave (none: not read yet). Only known abilities take a
    /// right away; unread or failed ones leave every right, so nothing is hidden or locked on a guess.
    pub fn read(read: Option<&AbilitiesRead>, on: &str) -> Rights {
        match read {
            Some(AbilitiesRead::Known(a)) => Rights::from(|privilege| a.allows(on, privilege)),
            Some(AbilitiesRead::Failed) | None => Rights::from(|_| true),
        }
    }

    /// The rights of the person signed in to `st` on the collection `on`.
    pub fn of(st: &AppState, on: &str) -> Rights {
        Rights::read(st.abilities.read().as_ref(), on)
    }

    /// May the person signed in to `st` read `on`? Unread or failed abilities say yes, as for the other rights: a link is not hidden on a
    /// guess, and the page it opens says itself when it is closed.
    pub fn reads(st: &AppState, on: &str) -> bool {
        Rights::may_read(st.abilities.read().as_ref(), on)
    }

    /// May the person read `on`, from what the read of the abilities gave (none: not read yet): only known abilities say no.
    pub fn may_read(read: Option<&AbilitiesRead>, on: &str) -> bool {
        match read {
            Some(AbilitiesRead::Known(a)) => a.allows(on, "select"),
            Some(AbilitiesRead::Failed) | None => true,
        }
    }

    /// What `read`, a read of `on`, answers; None when it is refused. A person who may not read `on` gets None without the request being sent: a
    /// request that is refused is a failed authorization in the security log (issues #1554 and #1574).
    pub async fn ask<T, E>(
        st: AppState,
        on: &str,
        read: impl Future<Output = Result<T, E>>,
    ) -> Option<T> {
        if !Rights::reads(&st, on) {
            return None;
        }
        read.await.ok()
    }

    /// May the person save the form: a new item needs `create`, an item that exists (or the one item of a single-item collection) `change`.
    pub fn saves(&self, editing: bool, single: bool) -> bool {
        if editing || single {
            self.change
        } else {
            self.create
        }
    }

    /// These rights on one item that exists: a row policy can close the change or the delete of it where the collection allows them
    /// (issue #555), and the server's answer for the item says so. A right the answer leaves out stays as it is: it is not known.
    pub fn on_item(self, item: ItemRights) -> Rights {
        Rights {
            change: self.change && item.update.unwrap_or(true),
            delete: self.delete && item.delete.unwrap_or(true),
            ..self
        }
    }

    /// The person may only read: no create, change or delete at all.
    pub fn read_only(&self) -> bool {
        !(self.create || self.change || self.delete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_wire::access_abilities::Abilities;

    /// What the server answered for the demo author, recorded (the same answer as the test of `access_abilities` in `headla-wire`).
    const AUTHOR: &str = r#"{"superuser":false,"granted":[{"on":"articles","privileges":["select","insert","update"]},{"on":"authors","privileges":["select"]}]}"#;

    fn rights(on: &str) -> Rights {
        let a: Abilities = serde_json::from_str(AUTHOR).unwrap();
        Rights::from(|p| a.allows(on, p))
    }

    // The closest test is `a_need_is_met_only_by_the_privilege_it_names` in `headla-wire`; it cannot be extended, because the wire crate
    // does not know which privilege each control of the content pages needs.
    #[test]
    fn a_person_who_may_only_read_gets_no_create_save_or_delete() {
        let authors = rights("authors");
        assert!(authors.read_only(), "the author may only read the authors");
        assert!(!authors.saves(true, false) && !authors.saves(false, false));
        assert!(
            !authors.saves(false, true),
            "nor the one item of a single-item collection"
        );
        let articles = rights("articles");
        assert_eq!(
            articles,
            Rights {
                create: true,
                change: true,
                delete: false
            }
        );
        assert!(
            !articles.read_only(),
            "the author may add and change articles"
        );
        assert!(articles.saves(true, false) && articles.saves(false, false));
        let new_only = Rights {
            create: true,
            ..Rights::default()
        };
        assert!(new_only.saves(false, false), "a new item needs only to add");
        assert!(!new_only.saves(true, false) && !new_only.saves(false, true));
        let change_only = Rights {
            change: true,
            ..Rights::default()
        };
        assert!(!change_only.saves(false, false) && change_only.saves(true, false));
        assert!(!Rights::from(|_| false).saves(true, true));
        assert!(!rights("site_settings").create && rights("site_settings").read_only());
        // Review of #545: while the abilities are unread or their read failed nothing is known, and #544 rules that an unknown is never
        // called closed: no read-only notice, no locked form. The server still refuses what is not allowed.
        for unknown in [None, Some(&AbilitiesRead::Failed)] {
            let r = Rights::read(unknown, "authors");
            assert!(!r.read_only(), "an unknown is not read-only");
            assert!(r.saves(true, false) && r.saves(false, false) && r.saves(false, true));
            assert!(r.delete);
        }
        let known = AbilitiesRead::Known(serde_json::from_str(AUTHOR).unwrap());
        assert_eq!(Rights::read(Some(&known), "authors"), rights("authors"));
        assert_eq!(Rights::read(Some(&known), "articles"), rights("articles"));
    }

    // The closest test is `a_person_who_may_only_read_gets_no_create_save_or_delete` above; it cannot be extended, because it is near
    // 50 lines and is about the rights on a whole collection, not on one item (review of #555).
    #[test]
    fn the_answer_for_one_item_narrows_the_rights_the_collection_gives() {
        // Issue #555: the row policies of one item narrow the rights; a right the item's answer leaves out stays as the abilities say.
        let articles = rights("articles");
        let theirs = ItemRights {
            update: Some(false),
            delete: Some(true),
        };
        assert_eq!(
            articles.on_item(theirs),
            Rights {
                create: true,
                ..Rights::default()
            },
            "a delete the collection refuses is not opened by the item"
        );
        assert!(
            !articles.on_item(theirs).saves(true, false),
            "no Save on an article of someone else"
        );
        assert_eq!(articles.on_item(ItemRights::default()), articles);
        let all = Rights::from(|_| true);
        let kept = ItemRights {
            update: Some(true),
            delete: Some(false),
        };
        assert_eq!(
            all.on_item(kept),
            Rights {
                create: true,
                change: true,
                delete: false
            },
            "a row policy closes the delete of this item"
        );
        let unasked = ItemRights {
            update: Some(true),
            delete: None,
        };
        assert!(
            all.on_item(unasked).delete,
            "a delete not asked about stays open"
        );
        assert_eq!(all.on_item(unasked), all);
    }

    // The closest test is `a_person_who_may_only_read_gets_no_create_save_or_delete` above; it cannot be extended, because it is about the
    // rights to change (create, change, delete), and that test is near 50 lines. Reading decides the model page's "Open items" entry and
    // the Activity tab of a person's page (issue #546).
    #[test]
    fn reading_is_known_only_from_known_abilities_and_an_unknown_is_never_closed() {
        let known = AbilitiesRead::Known(serde_json::from_str(AUTHOR).unwrap());
        assert!(
            Rights::may_read(Some(&known), "articles"),
            "the author reads the articles"
        );
        assert!(Rights::may_read(Some(&known), "authors"), "and the authors");
        assert!(
            !Rights::may_read(Some(&known), "headla:activity"),
            "but not the activity log, which no grant names"
        );
        assert!(
            Rights::may_read(Some(&AbilitiesRead::Failed), "headla:activity"),
            "a failed read hides nothing"
        );
        assert!(
            Rights::may_read(None, "headla:activity"),
            "nor does a read not made yet"
        );
    }
}
