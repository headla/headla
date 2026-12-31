//! A new item saved with "Save and stay" keeps its page (issue #802). The address moves from the new item to the item that was made,
//! and the page that showed the form goes on showing it: it is not drawn anew and does not read the item again, so text typed right
//! after the save stays. The page of an item is told apart by its key; the item made this way gets the key of the page it was made on.

use headla_core::Key;
use std::cell::RefCell;

/// The item made last with "Save and stay" and the key of the page it was made on, and how many such items were made.
#[derive(Default)]
struct Kept {
    made: Option<(String, Key, String)>,
    count: u64,
}

thread_local! {
    static KEPT: RefCell<Kept> = RefCell::new(Kept::default());
}

/// The key of the page of a new item of `collection`: after an item was made there with "Save and stay", the next new item gets a page
/// of its own.
fn new_key(collection: &str, count: u64) -> String {
    format!("{collection}-new-{count}")
}

/// The key of the item page of `collection` at `id` (a new item when `id` is None).
pub fn page_key(collection: &str, id: Option<Key>) -> String {
    KEPT.with(|k| {
        let k = k.borrow();
        match (id, &k.made) {
            (None, _) => new_key(collection, k.count),
            (Some(i), Some((c, made, key))) if c == collection && *made == i => key.clone(),
            (Some(i), _) => format!("{collection}-{i}"),
        }
    })
}

/// The new item of `collection` on the page was saved with "Save and stay" as `id`: its page stays the page it was made on.
pub fn keep(collection: &str, id: Key) {
    KEPT.with(|k| {
        let mut k = k.borrow_mut();
        let key = new_key(collection, k.count);
        k.made = Some((collection.to_string(), id, key));
        k.count += 1;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(n: u64) -> Key {
        Key::read(&n.to_string()).expect("a number is a key")
    }

    #[test]
    fn a_new_item_saved_with_save_and_stay_keeps_the_page_it_was_made_on() {
        let new = page_key("articles", None);
        assert_eq!(page_key("articles", Some(key(18))), "articles-18");
        keep("articles", key(18));
        assert_eq!(
            page_key("articles", Some(key(18))),
            new,
            "the page of the new item goes on showing the item it made"
        );
        // Any other item, of this collection or another, has a page of its own.
        assert_eq!(page_key("articles", Some(key(5))), "articles-5");
        assert_eq!(page_key("authors", Some(key(18))), "authors-18");
    }

    #[test]
    fn the_next_new_item_starts_on_a_page_of_its_own() {
        let first = page_key("articles", None);
        keep("articles", key(7));
        let next = page_key("articles", None);
        assert_ne!(
            next, first,
            "a new item after the save starts with a blank form"
        );
        assert_ne!(next, page_key("articles", Some(key(7))));
        keep("articles", key(8));
        assert_eq!(page_key("articles", Some(key(8))), next);
        assert_ne!(page_key("articles", Some(key(7))), next);
    }
}
