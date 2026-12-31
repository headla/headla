//! The buttons of a field row in the data model: edit and delete, and the "…" menu that holds them and the moves on a phone. A field is
//! moved by its handle (`field_order.rs`), so the row has no arrows (issue #490).

use super::actions::move_field;
use super::field_editor::FieldDraft;
use super::field_order::Order;
use super::order::moved;
use crate::app::state::{AppState, Rights};
use crate::components::{icons, Popover, PopoverButton};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::model::system::field_stays;

/// What a person with `rights` on the data model may do with `field` of `collection`: a field Headla gives every file stays, so nobody
/// deletes it (issue #1447).
fn rights_on(rights: Rights, collection: &str, field: &str) -> Rights {
    Rights {
        delete: rights.delete && !field_stays(collection, field),
        ..rights
    }
}

/// Edit and Delete of a field row. Delete is quiet (red on hover): eleven red buttons were the loudest thing on the page (issue #342).
/// On a phone, Edit and a "…" menu with Move up, Move down and Delete. Edit and the moves need `update` on the data model, Delete needs
/// `delete` (issue #546).
#[component]
pub fn FieldActions(
    edit: FieldDraft,
    name: String,
    /// What the row calls the field (its label): the name of the "…" menu.
    title: String,
    order: Order,
    draft: Signal<Option<FieldDraft>>,
    error: Signal<String>,
    confirm: Signal<Option<String>>,
    pending: Signal<Option<Vec<String>>>,
    rights: Rights,
) -> Element {
    let st = use_context::<AppState>();
    let rights = rights_on(rights, &order.collection, &name);
    let (mut draft, mut error, mut confirm) = (draft, error, confirm);
    let (up, down) = (
        moved(&order.fields, &name, false),
        moved(&order.fields, &name, true),
    );
    let collection = order.collection.clone();
    let go = move |next: Option<Vec<String>>| {
        let collection = collection.clone();
        EventHandler::new(move |()| {
            if let Some(next) = next.clone() {
                move_field(st, collection.clone(), next, pending);
            }
        })
    };
    let (on_up, on_down) = (go(up.clone()), go(down.clone()));
    let gone = name.clone();
    let on_delete = EventHandler::new(move |()| confirm.set(Some(gone.clone())));
    rsx! {
        div { class: "field-actions", "data-align-ink-end": "^.dt .dt-toolbar",
            if rights.change {
                button { class: "btn btn-default btn-sm", "data-testid": "field-edit-{name}", onclick: move |_| { error.set(String::new()); draft.set(Some(edit.clone())); }, {t!("common-edit")} }
            }
            if rights.delete {
                button { class: "btn btn-default btn-sm btn-quiet-danger field-delete", "data-testid": "field-delete-{name}", onclick: move |_| on_delete.call(()), {t!("common-delete")} }
            }
            FieldMenu { name: name.clone(), title, up: up.is_some(), down: down.is_some(), on_up, on_down, on_delete, rights }
        }
    }
}

/// The "…" menu of a field row on a phone: Move up, Move down and Delete, so a phone can reorder fields too (issue #342).
#[component]
fn FieldMenu(
    name: String,
    title: String,
    up: bool,
    down: bool,
    on_up: EventHandler<()>,
    on_down: EventHandler<()>,
    on_delete: EventHandler<()>,
    rights: Rights,
) -> Element {
    let mut open = use_signal(|| false);
    let id = format!("field-menu-{name}");
    let mut items = vec![];
    if rights.change {
        items.push((t!("model-model-move-up-2"), "up", up, on_up));
        items.push((t!("model-model-move-down-2"), "down", down, on_down));
    }
    if rights.delete {
        items.push((t!("common-delete"), "delete", true, on_delete));
    }
    if items.is_empty() {
        return rsx! {};
    }
    rsx! {
        PopoverButton { id: id.clone(), open, menu: true, label: t!("model-model-field-more-actions", field = isolate(&title)),
            testid: "field-menu-{name}", class: "btn btn-default icon-btn field-menu",
            {icons::icon("ellipsis", 16)}
        }
        Popover { id, open, menu: true, label: t!("components-page-head-more-actions"), testid: "field-menu-list-{name}",
            for (label, what, on, call) in items {
                button { key: "{what}", class: if what == "delete" { "menu-item danger" } else { "menu-item" }, r#type: "button", role: "menuitem",
                    tabindex: "-1", disabled: !on, "data-testid": "field-menu-{what}",
                    onclick: move |_| { open.set(false); call.call(()); },
                    "{label}"
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test, `the_menu_of_a_collection_offers_only_what_the_person_may_do` in `head.rs`, is about the header of the page.
    #[test]
    fn a_field_every_file_has_is_changed_but_not_deleted() {
        let all = Rights::from(|_| true);
        let kept = Rights {
            delete: false,
            ..all
        };
        assert_eq!(rights_on(all, "files", "storage"), kept);
        assert_eq!(rights_on(all, "files", "alt_text"), all);
        assert_eq!(rights_on(all, "articles", "title"), all);
        let reader = Rights::default();
        assert_eq!(rights_on(reader, "files", "alt_text"), reader);
    }
}
