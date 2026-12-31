//! The one line that says the person may only read this item (issue #545): a single-item collection is a page, and an item the person
//! may delete and not change is not said to be safe from a delete.

use crate::app::state::CollectionInfo;
use crate::components::Alert;
use crate::i18n::t;
use dioxus::prelude::*;

/// The title and the text of the read-only notice: a single-item collection is a page; an item the person may delete (`deletes`) and not
/// change is not said to be safe from a delete (issue #545 review).
fn notice_text(info: &CollectionInfo, deletes: bool) -> (String, String) {
    if info.is_single {
        (
            t!("items-item-read-only-page"),
            t!("items-item-read-only-page-why"),
        )
    } else if deletes {
        (
            t!("items-item-read-only", noun = info.one()),
            t!("items-item-read-only-may-delete-why"),
        )
    } else {
        (
            t!("items-item-read-only", noun = info.one()),
            t!("items-item-read-only-why"),
        )
    }
}

/// The one line that says the person may only read this item (issue #545).
#[component]
pub fn ReadOnlyNotice(info: CollectionInfo, deletes: bool) -> Element {
    let (title, text) = notice_text(&info, deletes);
    rsx! {
        div { style: "margin-bottom:1rem",
            Alert { icon: "eye", title, role: "status".to_string(), testid: "item-read-only", "{text}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `a_person_who_may_only_read_gets_no_create_save_or_delete` (`rights.rs`); it cannot be extended, because it knows
    // the rights and not the words of the notice (issue #545 review).
    #[test]
    fn the_notice_never_says_an_item_cannot_be_deleted_to_one_who_may_delete_it() {
        let authors = CollectionInfo {
            singular: "Author".into(),
            ..CollectionInfo::default()
        };
        let (title, why) = notice_text(&authors, false);
        assert_eq!(title, "You can only read this author");
        assert!(why.contains("not change or delete"), "{why}");
        let (_, why) = notice_text(&authors, true);
        assert!(why.contains("delete it, but not change"), "{why}");
        let single = CollectionInfo {
            is_single: true,
            ..authors
        };
        assert_eq!(notice_text(&single, true).0, "You can only read this page");
    }
}
