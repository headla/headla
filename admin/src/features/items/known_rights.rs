//! Whether the rights of the person on one item are known now (issue #1554). The server shows the draft, the versions and the scheduled
//! changes of an item only to a person who may change it, and logs a refused request as a failed authorization. A save can close the item
//! to the person who saved it, so the rights read before the save say nothing after it: what the server gave is kept with the state of
//! the page it was read in, and the page asks for those parts only when the two are the same and the change is allowed.

use crate::app::state::Rights;
use headla_wire::items::ItemRights;

/// The rights on one item as the server gave them, and the state of the page they were read in (`at`); none: not read yet.
pub type Read<S> = Option<(S, ItemRights)>;

/// May the person change the item, now that the page is in the state `now`? None while that is not known: the rights were not read, or
/// something changed since. `on_collection` are the rights on its collection, which `read` narrows.
pub fn may_change<S: PartialEq>(on_collection: Rights, read: Read<S>, now: S) -> Option<bool> {
    let (at, item) = read?;
    (at == now).then(|| on_collection.on_item(item).change)
}

/// The answer once it is known. While it is not, this waits for ever: the resource that asked keeps what it last read, and starts anew when
/// a signal it read (the rights, the state of the page) changes.
pub async fn when_known(may_change: Option<bool>) -> bool {
    match may_change {
        Some(may) => may,
        None => std::future::pending().await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `the_answer_for_one_item_narrows_the_rights_the_collection_gives` in `app/state/rights.rs`; it cannot be
    // extended, because it is about which rights an answer gives and knows nothing of when the answer was read.
    #[test]
    fn the_rights_are_known_only_in_the_state_they_were_read_in() {
        let all = Rights::from(|_| true);
        let item = |update| ItemRights {
            update: Some(update),
            delete: None,
        };
        assert_eq!(may_change(all, None, 1), None, "not read yet");
        assert_eq!(may_change(all, Some((1, item(true))), 1), Some(true));
        assert_eq!(may_change(all, Some((1, item(false))), 1), Some(false));
        assert_eq!(
            may_change(all, Some((1, item(true))), 2),
            None,
            "a save came after the read"
        );
        assert_eq!(
            may_change(Rights::default(), Some((1, item(true))), 1),
            Some(false),
            "the item opens nothing the collection closes"
        );
    }
}
