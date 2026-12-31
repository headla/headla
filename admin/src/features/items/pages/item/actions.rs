//! What the item page does: save (create or change, and then go to the list, stay, or start another) and delete.

use super::changes;
use super::problems::{self, Problems};
use super::values::{form_of, payload};
use super::{Editing, Texts};
use crate::app::state::{AppState, CollectionInfo};
use crate::features::items;
use crate::features::items::api as items_api;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::Key;
use headla_wire::items::Item;

/// Where the person is after a save.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    /// Back on the list of the collection (the Save button).
    List,
    /// On the item, now saved (`Ctrl+S`, "Save and stay"); a new item opens as an item of its own.
    Stay,
    /// On a blank form for the next item ("Save and add another").
    Another,
}

impl After {
    /// Where the person goes when the form has text that was typed while the save ran (`typed`): it was not sent, so they stay on the item,
    /// which shows it as a change, and neither the list nor a blank form takes it away (issue #1470).
    fn with_text_left(self, typed: bool) -> After {
        if typed {
            After::Stay
        } else {
            self
        }
    }
}

/// Say what is wrong: each problem at its field, the message that belongs to no field in the banner, and the keyboard focus on the first field
/// that is wrong (issue #256).
pub(super) fn show(info: &CollectionInfo, ed: Editing, found: Problems, banner: Option<String>) {
    let Editing {
        mut error,
        mut problems,
        ..
    } = ed;
    let first = problems::first(info, &found);
    problems.set(found);
    error.set(banner.unwrap_or_default());
    if let Some(field) = first {
        spawn(async move {
            // After the messages are drawn.
            gloo_timers::future::sleep(std::time::Duration::ZERO).await;
            crate::platform::invalid::focus(&format!("field-{field}"));
        });
    }
}

pub fn save(st: AppState, info: CollectionInfo, ed: Editing, after: After) {
    let Editing {
        mut error,
        mut busy,
        item_id,
        form,
        ..
    } = ed;
    if *busy.peek() {
        return;
    }
    // An item that exists and has not been changed has nothing to save (Save waits for a change, and so does Ctrl+S).
    let changed = changes::changed(&info, &form.peek(), &ed.initial.peek());
    let new = item_id.peek().is_none() && !info.is_single;
    if changed.is_empty() && !new {
        return;
    }
    // What can be known without a request is said at once.
    let before = problems::before_sending(&info, &form.peek(), |field| {
        new || changed.iter().any(|c| c == field)
    });
    if !before.is_empty() {
        show(&info, ed, before, None);
        return;
    }
    // Only what the person may write there, and an unread field only when typed into (issue #589).
    let body = match payload(&info, &form.peek(), new, &changed) {
        Ok(b) => b,
        Err(e) => {
            error.set(e);
            return;
        }
    };
    // What is typed while the save runs is not sent, so it is a change after it (issue #1470).
    let sent = form.peek().clone();
    busy.set(true);
    error.set(String::new());
    let mut problems = ed.problems;
    problems.set(Problems::new());
    spawn(async move {
        let current = *item_id.peek();
        let result = items_api::save(st, &info.name, current, info.is_single, &body).await;
        busy.set(false);
        match result {
            Ok(made) => {
                // Before anything is read again: what the person may do with the item is not known until it is read after this save.
                let mut saves = ed.saves;
                saves += 1;
                let existed = current.is_some() || info.is_single;
                let said = if existed {
                    t!("items-item-saved", noun = info.one_start())
                } else {
                    t!("items-item-item-created", noun = info.one_start())
                };
                st.notify(said, false);
                st.reload_schema().await;
                finish(st, &info, ed, after, (made, body, sent));
            }
            Err(refused) => {
                let (found, banner) = problems::from_refused(&info, &refused);
                show(&info, ed, found, banner);
            }
        }
    });
}

/// After a save of `saved`, read from the form `sent`, which made the item `made` if it was new: only what was typed since is left to discard,
/// and the person goes on where `after` says, or stays with that text.
fn finish(
    st: AppState,
    info: &CollectionInfo,
    ed: Editing,
    after: After,
    (made, saved, sent): (Option<Key>, Item, Texts),
) {
    let Editing {
        mut initial,
        mut item_id,
        ..
    } = ed;
    let typed = !changes::changed(info, &ed.form.peek(), &sent).is_empty();
    initial.set(sent);
    // The heading says what was just saved, not what was loaded.
    let mut loaded = ed.loaded;
    let mut now = loaded
        .peek()
        .as_ref()
        .map(|i| i.0.clone())
        .unwrap_or_default();
    now.extend(saved.0);
    if let Some(id) = made.or(*item_id.peek()) {
        now.insert("id".into(), id.into());
    }
    loaded.set(Some(Item(now)));
    let mut unsaved = st.unsaved;
    unsaved.set(typed);
    let name = info.name.clone();
    match after.with_text_left(typed) {
        _ if info.is_single => rights_anew(st, info, ed),
        After::List => st.navigate(Route::Items(items::Route::List(name))),
        After::Stay => {
            if let Some(id) = made {
                item_id.set(Some(id));
                // The page stays as it is, and what the server stored (a date it filled in, what the person may do with the item) is
                // read into it without touching what the person types meanwhile (issue #802).
                super::stay::keep(&name, id);
                st.replace(Route::Items(items::Route::Edit(name, id)));
                let info = info.clone();
                spawn(async move {
                    let _ = super::load::read_into(st, &info, ed, false).await;
                });
            } else {
                rights_anew(st, info, ed);
            }
            // A save from the menu leaves the focus nowhere: the page takes it back.
            crate::app::arrival::arrive_if_lost();
        }
        After::Another => blank(st, info, ed),
    }
}

/// Read again what the person may do with the item that was saved and stays on the page.
fn rights_anew(st: AppState, info: &CollectionInfo, ed: Editing) {
    let info = info.clone();
    spawn(async move { super::load::read_rights(st, &info, ed).await });
}

/// A blank form for the next item, at the address of a new item.
fn blank(st: AppState, info: &CollectionInfo, ed: Editing) {
    let Editing {
        mut form,
        mut initial,
        mut item_id,
        mut loaded,
        ..
    } = ed;
    let fresh = form_of(info, None);
    form.set(fresh.clone());
    initial.set(fresh);
    item_id.set(None);
    loaded.set(None);
    crate::platform::dom::scroll_main_to_top();
    // The next item starts in its first field.
    crate::app::arrival::arrive();
    let new = Route::Items(items::Route::New(info.name.clone()));
    if st.route() != new {
        st.replace(new);
    }
}

pub fn delete(st: AppState, info: CollectionInfo, ed: Editing) {
    let Editing {
        mut confirm,
        item_id,
        ..
    } = ed;
    confirm.set(false);
    spawn(async move {
        let Some(i) = *item_id.peek() else { return };
        match items_api::remove(st, &info.name, i).await {
            Ok(_) => {
                st.notify(
                    t!("items-item-item-deleted", noun = info.one_start()),
                    false,
                );
                st.reload_schema().await;
                st.go(Route::Items(items::Route::List(info.name.clone())));
            }
            Err(e) => st.notify(e, true),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    // New test: this file had none, because what it does needs the browser; the self-test step `typed-while-saving` saves in each of these ways.
    #[test]
    fn a_save_leaves_the_item_only_when_nothing_was_typed_meanwhile() {
        for after in [After::List, After::Stay, After::Another] {
            assert_eq!(after.with_text_left(false), after);
            assert_eq!(after.with_text_left(true), After::Stay);
        }
    }
}
