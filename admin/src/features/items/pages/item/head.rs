//! The top of the item page (issue #276): the breadcrumb, which already links back, and one row with the title and, on its right, Cancel,
//! Delete, Save and the button of the details panel. The description of the collection is the tooltip of the title. The row is the bar that
//! stays at the top of the page while the form scrolls.

use super::bar::ItemBar;
use super::Editing;
use crate::app::state::CollectionInfo;
use crate::components::lucide::CollectionTile;
use crate::components::{Breadcrumbs, Crumb, PageHead};
use crate::features::items;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_wire::items::Item;

fn heading(info: &CollectionInfo, item: &Option<Item>, editing: bool) -> String {
    if info.is_single {
        info.title()
    } else if editing {
        item.as_ref()
            .map(|i| info.label_of(i))
            .unwrap_or_else(|| t!("items-item-edit", noun = info.one()))
    } else {
        t!("items-item-new", noun = info.one())
    }
}

/// Content / Articles / Edit item (View item for a person who may only read it, issue #545).
fn crumbs(info: &CollectionInfo, editing: bool, read_only: bool) -> Vec<Crumb> {
    let mut out = vec![
        Crumb::here(&t!("common-content")),
        Crumb::to(
            &info.title(),
            Route::Items(items::Route::List(info.name.clone())),
        ),
    ];
    if !info.is_single {
        let here = if read_only {
            t!("items-item-view", noun = info.one())
        } else if editing {
            t!("items-item-edit", noun = info.one())
        } else {
            t!("items-item-new", noun = info.one())
        };
        out.push(Crumb::here(&here));
    }
    out
}

/// The one word of the state, for a chip with little room beside the title (issue #1023).
fn short_state(exists: bool, count: usize) -> String {
    if exists && count == 0 {
        t!("items-item-state-saved")
    } else {
        t!("items-item-state-unsaved")
    }
}

/// The state chip beside the title: "Saved" or "Not saved yet" (issue #317), and while something changed the count of changes in the same
/// chip, so the state is always said in one place and the bar does not move (issue #363).
fn save_state(exists: bool, count: usize) -> String {
    match (count, exists) {
        (0, true) => t!("items-item-state-saved"),
        (0, false) => t!("items-item-state-new"),
        (n, _) => t!("items-item-unsaved", count = n),
    }
}

#[component]
pub fn ItemHead(info: CollectionInfo, item: Option<Item>, ed: Editing, count: usize) -> Element {
    let editing = (ed.item_id)().is_some();
    let st = use_context::<crate::app::state::AppState>();
    let read_only = !ed.rights(&st, &info).saves(editing, info.is_single);
    // Nothing can be saved on a page the person may only read, so it has no chip: the notice under the header says it (issue #545 review).
    let (status, status_short) = if read_only {
        (String::new(), String::new())
    } else {
        let exists = editing || info.is_single;
        (save_state(exists, count), short_state(exists, count))
    };
    rsx! {
        Breadcrumbs { crumbs: crumbs(&info, editing, read_only) }
        PageHead {
            title: heading(&info, &item, editing),
            status,
            status_short,
            hint: info.description.clone(),
            bar: t!("items-item-actions"),
            lead: rsx! { CollectionTile { icon: info.icon.clone(), color: info.color.clone() } },
            ItemBar { info: info.clone(), ed, count }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest: the test under it, which knows the crumbs only. The words of the chip have no other unit test.
    #[test]
    fn the_short_word_of_the_state_says_whether_something_waits_to_be_saved() {
        assert_eq!(short_state(true, 0), "Saved");
        assert_eq!(short_state(true, 2), "Unsaved");
        assert_eq!(short_state(false, 0), "Unsaved");
        assert_eq!(short_state(false, 1), "Unsaved");
    }

    // The closest tests are those of `rights.rs`; they cannot be extended, because they know the rights and not the crumb drawn from them.
    #[test]
    fn the_last_crumb_says_view_to_a_person_who_may_only_read() {
        let authors = CollectionInfo {
            name: "authors".into(),
            singular: "Author".into(),
            plural: "Authors".into(),
            ..CollectionInfo::default()
        };
        let last = |editing: bool, read_only: bool| {
            crumbs(&authors, editing, read_only)
                .last()
                .map(|c| c.label.clone())
                .unwrap_or_default()
        };
        assert_eq!(last(true, true), "View author");
        assert_eq!(last(true, false), "Edit author");
        assert_eq!(last(false, false), "New author");
        let single = CollectionInfo {
            is_single: true,
            ..authors.clone()
        };
        assert_eq!(
            crumbs(&single, true, true).len(),
            2,
            "a single-item collection has no crumb for the item"
        );
    }
}
