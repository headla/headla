//! The Item cell of a rename in the activity list: the old and the new key, so the list shows what was renamed without opening the
//! entry (issue #225). A collection reads "rn_posts → rn_articles"; a field reads "rn_posts: status → state", its collection first.
//! Every name is the key the data stores, as the panel's Name row shows it, and the arrow is joined to both keys by no-break
//! spaces, so a line never ends on it and the old and the new key stay together (issue #425).

use super::rows::item_label;
use crate::components::data_table::Change;
use crate::i18n::t;
use headla_wire::activity::{Entry, Fields};
use headla_wire::tokens::ApiToken;
use headla_wire::users::User;

/// The arrow between an old and a new key, joined to both by no-break spaces.
const ARROW: &str = "\u{a0}→\u{a0}";

/// The `key` a side of a rename entry holds (`before` or `after`).
fn key_in(side: &Option<Fields>) -> Option<&str> {
    side.as_ref()?.get("key")?.as_str()
}

/// The words of a rename: "old → new" for a collection; for a field "collection: old → new", the collection key read from the item,
/// which holds `collection.new`. `None` for any other entry, or when a side has no key.
pub fn rename_text(
    collection: &str,
    item: &str,
    before: &Option<Fields>,
    after: &Option<Fields>,
) -> Option<String> {
    let (old, new) = (key_in(before)?, key_in(after)?);
    match collection {
        "collections" => Some(format!("{old}{ARROW}{new}")),
        "fields" => {
            let (owner, _) = item.split_once('.')?;
            Some(format!("{owner}: {old}{ARROW}{new}"))
        }
        _ => None,
    }
}

/// The changes a rename shows in the panel: its name, from the old key to the new one, named in words (not the field `key`).
pub fn rename_changes(a: &Entry) -> Option<Vec<Change>> {
    if a.action != "rename" {
        return None;
    }
    let (old, new) = (key_in(&a.before)?, key_in(&a.after)?);
    Some(vec![Change {
        field: t!("activity-activity-rename-name").to_string(),
        name: None,
        before: old.to_string(),
        after: new.to_string(),
        system: false,
        label: true,
        fresh: false,
    }])
}

/// What the Item column says for an entry: the old and the new key of a rename, and for any other entry what `item_label` says.
pub fn shown_item(users: &[User], tokens: &[ApiToken], a: &Entry) -> String {
    if a.action == "rename" {
        if let Some(text) = rename_text(&a.collection, &a.item, &a.before, &a.after) {
            return text;
        }
    }
    item_label(users, tokens, &a.collection, &a.item)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key(k: &str) -> Option<Fields> {
        json!({ "key": k }).as_object().cloned()
    }

    #[test]
    fn a_collection_rename_reads_old_then_new() {
        assert_eq!(
            rename_text(
                "collections",
                "rn_articles",
                &key("rn_posts"),
                &key("rn_articles")
            ),
            Some("rn_posts\u{a0}→\u{a0}rn_articles".into()),
            "the arrow is joined to both keys, so a line never ends on it"
        );
    }

    #[test]
    fn a_field_rename_names_its_collection_by_its_key_as_it_names_the_field() {
        assert_eq!(
            rename_text("fields", "rn_posts.state", &key("status"), &key("state")),
            Some("rn_posts: status\u{a0}→\u{a0}state".into()),
            "keys only, as the Name row shows them, and the arrow joined to both keys (issue #425)"
        );
        assert_eq!(
            rename_text("fields", "no_dot", &key("a"), &key("b")),
            None,
            "an item without its collection has no words"
        );
    }

    #[test]
    fn a_missing_key_or_another_collection_has_no_rename_words() {
        assert_eq!(rename_text("collections", "x", &None, &key("x")), None);
        assert_eq!(rename_text("articles", "7", &key("a"), &key("b")), None);
    }

    // The rows test `item_label` is the closest one; a rename needs both keys, so its words are tested here.
    #[test]
    fn a_rename_shows_its_name_in_words_with_both_keys() {
        let a = Entry {
            id: 1,
            action: "rename".into(),
            user: None,
            timestamp: "2026-11-24T09:30:15Z".into(),
            collection: "collections".into(),
            item: "rn_articles".into(),
            ip_address: None,
            user_agent: None,
            request_id: None,
            before: key("rn_posts"),
            after: key("rn_articles"),
        };
        let changes = rename_changes(&a).unwrap_or_default();
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].field, "Name");
        assert_eq!(
            (changes[0].before.as_str(), changes[0].after.as_str()),
            ("rn_posts", "rn_articles")
        );
        // The name is a word of the admin, not a stored key, in a language without capitals too (issue #425).
        assert!(changes[0].label, "the rename row is named by a label");
        let (lang, word) = ("ar", "الاسم");
        let _back = English;
        crate::i18n::set_language(lang);
        let shown = rename_changes(&a).unwrap_or_default();
        assert_eq!(
            shown.first().map(|c| (c.field.as_str(), c.label)),
            Some((word, true))
        );
        // The row's text (tooltip and CSV) holds the old and the new key, as the Item cell shows them (issue #425).
        let row = super::super::rows::rows(std::slice::from_ref(&a), None, &[], None).remove(0);
        assert_eq!(
            row.text.get(3).map(String::as_str),
            Some("rn_posts → rn_articles")
        );
    }

    /// Puts the admin back in English when a test that changed the language ends, even when it fails.
    struct English;
    impl Drop for English {
        fn drop(&mut self) {
            crate::i18n::set_language("en");
        }
    }

    #[test]
    fn an_entry_that_is_not_a_rename_keeps_its_item() {
        let a = Entry {
            id: 1,
            action: "create".into(),
            user: None,
            timestamp: "2026-11-24T09:30:15Z".into(),
            collection: "articles".into(),
            item: "7".into(),
            ip_address: None,
            user_agent: None,
            request_id: None,
            before: key("a"),
            after: key("b"),
        };
        assert_eq!(shown_item(&[], &[], &a), "7");
    }
}
