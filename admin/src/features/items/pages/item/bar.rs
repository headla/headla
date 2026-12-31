//! The buttons of the item page, in the header beside the title: Discard changes, Cancel (a new item), Delete, and Save
//! with its menu ("Save and stay", "Save and add another"). The header stays at the top of the page while the form scrolls. A person who
//! may not save the item gets no Save and no Discard, and one who may not delete it no Delete (issue #545).

use super::actions::{self, After};
use super::drafting;
use super::Editing;
use crate::app::state::{AppState, CollectionInfo};
use crate::components::{icons, Popover, PopoverButton};
use crate::features::items;
use crate::i18n::t;
use crate::platform::keys::SAVE_STAY;
use crate::router::Route;
use dioxus::prelude::*;

/// Save, and the menu of the other ways to save (not for a single-item collection: it has only the one way).
#[component]
fn SaveButtons(info: CollectionInfo, ed: Editing, idle: bool) -> Element {
    let st = use_context::<AppState>();
    let mut open = use_signal(|| false);
    // Nothing to save: an item that exists and is as it was saved (a new item may be saved as it is).
    let saving = (ed.busy)();
    // Both halves share one enabled state: with nothing to save both are disabled, and keep the blue look (issue #363, #267).
    let busy = saving || idle;
    let (for_list, for_stay, for_another, for_draft) =
        (info.clone(), info.clone(), info.clone(), info.clone());
    let single = info.is_single;
    let editing = (ed.item_id)().is_some();
    rsx! {
        div { class: "split-btn",
            // With nothing to save the two halves are a paler blue (disabled), with something to save both are blue: one split button, one
            // look in each state (second review of issue #250, review of #437: grey lost the main action's blue).
            button { class: "btn btn-filled", r#type: "button", "data-testid": "save", disabled: busy,
                // With nothing to save the tooltip says why Save is not available (issue #979).
                title: if idle && !saving { Some(t!("common-nothing-to-save")) } else { None },
                onclick: move |_| actions::save(st, for_list.clone(), ed, After::List),
                if saving { {t!("common-saving")} } else { {t!("common-save")} }
            }
            if !single {
                PopoverButton { id: "save-menu", open, menu: true, label: t!("items-item-more-ways-to-save"), keys: SAVE_STAY,
                    testid: "save-more",
                    // Joined to Save in every state (reviews of issue #250); it still offers "Save as draft" when nothing changed.
                    // With nothing to save the menu half is disabled like Save (issue #341, #363: one look, one state).
                    class: "btn btn-filled icon-btn split-more",
                    disabled: busy, {icons::icon("chevron-down", 16)} }
                Popover { id: "save-menu", open, menu: true, label: t!("items-item-more-ways-to-save"), testid: "save-menu-list",
                    button { class: "menu-item", r#type: "button", role: "menuitem", tabindex: "-1", "data-testid": "save-stay", disabled: busy,
                        onclick: move |_| { open.set(false); actions::save(st, for_stay.clone(), ed, After::Stay); },
                        span { class: "menu-title", {t!("items-item-save-and-stay")} }
                        span { class: "menu-hint", {t!("items-item-save-and-stay-hint")} } }
                    button { class: "menu-item", r#type: "button", role: "menuitem", tabindex: "-1", "data-testid": "save-another", disabled: busy,
                        onclick: move |_| { open.set(false); actions::save(st, for_another.clone(), ed, After::Another); },
                        span { class: "menu-title", {t!("items-item-save-and-add-another")} }
                        span { class: "menu-hint", {t!("items-item-save-and-add-another-hint")} } }
                    if editing {
                        // Said without the word "draft" in the title, so that it never reads against the status the form shows.
                        button { class: "menu-item", r#type: "button", role: "menuitem", tabindex: "-1", "data-testid": "save-draft", disabled: busy,
                            onclick: move |_| { open.set(false); drafting::save_draft(st, for_draft.clone(), ed); },
                            span { class: "menu-title", {t!("items-item-save-as-draft")} }
                            span { class: "menu-hint", {t!("items-item-save-as-draft-hint")} } }
                    }
                }
            }
        }
    }
}

/// "Discard changes" puts the saved text back. One rule at every width: it is drawn on an item that exists (a single item too), in the
/// same place every time, before Delete, and while nothing changed it is disabled but still readable, so the bar does not move at the
/// first change (issue #363) and no width shows another set of buttons (issue #442).
#[component]
fn Discard(count: usize, ed: Editing) -> Element {
    let (mut form, initial, mut error) = (ed.form, ed.initial, ed.error);
    let idle = count == 0;
    rsx! {
        button { class: "btn btn-default discard-changes", r#type: "button", "data-testid": "discard-changes", disabled: idle,
            "aria-label": t!("items-item-discard-changes"), title: t!("items-item-discard-changes"),
            onclick: move |_| { form.set(initial.peek().clone()); error.set(String::new()); },
            {icons::icon("undo-2", 16)}
            // The short word at every width, so the button does not change with the window (issues #369, #1023).
            span { class: "bar-word", {t!("items-item-discard")} } }
    }
}

/// Does the page have Discard changes: an item that exists, or the one item of a single-item collection, which the person may save.
fn shows_discard(info: &CollectionInfo, ed: &Editing, may_save: bool) -> bool {
    ((ed.item_id)().is_some() || info.is_single) && may_save
}

#[component]
pub fn ItemBar(info: CollectionInfo, ed: Editing, count: usize) -> Element {
    let st = use_context::<AppState>();
    let editing = (ed.item_id)().is_some();
    let mut confirm = ed.confirm;
    let back = info.name.clone();
    let idle = count == 0 && (editing || info.is_single);
    let rights = ed.rights(&st, &info);
    let may_save = rights.saves(editing, info.is_single);
    rsx! {
        // An item that exists has the breadcrumb as its way back, and Discard beside Delete: no button comes or goes at the first change
        // (issue #363). A new item keeps Cancel.
        if shows_discard(&info, &ed, may_save) {
            Discard { count, ed }
        }
        if !editing && !info.is_single {
            button { class: "btn btn-default", r#type: "button", "data-testid": "cancel-item",
                onclick: move |_| st.navigate(Route::Items(items::Route::List(back.clone()))),
                {t!("common-cancel")} }
        }
        if editing && !info.is_single && rights.delete {
            button { class: "btn btn-danger", r#type: "button", "data-testid": "delete-item", title: t!("items-item-delete"),
                onclick: move |_| confirm.set(true),
                {icons::icon("trash", 16)} span { class: "bar-word", {t!("items-item-delete")} } }
        }
        if may_save {
            SaveButtons { info: info.clone(), ed, idle }
        }
    }
}
