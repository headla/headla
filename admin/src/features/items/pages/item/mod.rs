//! Create or edit one item (single-item collections always edit their one item). A person who may only read the item sees it with every
//! field disabled, no Save, Delete or Discard, and a short notice (issue #545).

mod actions;
mod area;
mod bar;
mod changes;
mod draft;
mod draft_links;
mod draft_values;
mod drafting;
mod field_input;
mod follow;
mod head;
mod live;
mod load;
mod lock;
mod notice;
pub mod part;
mod problems;
mod read_value;
mod relation_choices;
mod rows;
mod sections;
mod seen_draft;
mod shortcut;
mod stay;
mod values;

pub use draft_links::use_link_names;
pub use draft_values::DraftValues;
pub use stay::page_key;
pub use values::to_text;

use crate::api::Refused;
use crate::app::state::Rights;
use crate::app::state::{AppState, CollectionInfo};
use crate::components::Loader;
use crate::components::{Confirm, ErrorAlert, NotFound};
use crate::features::items::known_rights;
use crate::features::items::versions::Seen;
use crate::i18n::{isolate, t};
use crate::presentation::shared::Offered;
use area::ItemArea;
use dioxus::prelude::*;
use draft::DraftNotice;
use head::ItemHead;
use headla_core::Key;
use headla_wire::items::Item;
use notice::ReadOnlyNotice;
use shortcut::use_save_shortcut;
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

type Texts = HashMap<String, String>;

/// The state of the page the rights on its item belong to: the reload it shows and how many saves it made.
type Moment = (u64, u64);

/// The page's working state, shared with its parts.
#[derive(Clone, Copy, PartialEq)]
pub struct Editing {
    pub form: Signal<HashMap<String, String>>,
    /// The form as it was loaded or last saved: the form differs from it when there are changes to lose.
    pub initial: Signal<HashMap<String, String>>,
    /// The item the form was loaded with (its label is the heading).
    pub loaded: Signal<Option<Item>>,
    pub item_id: Signal<Option<Key>>,
    pub error: Signal<String>,
    pub busy: Signal<bool>,
    /// What is wrong with each field after a save that did not go through (the message by the key of the field).
    pub problems: Signal<problems::Problems>,
    pub confirm: Signal<bool>,
    /// What the row policies of the loaded item let the person do (issue #555), and the state of the page it was read in; nothing known
    /// before it is loaded.
    pub item_rights: Signal<known_rights::Read<Moment>>,
    /// How many saves the page has made: each can change what the person may do with the item (issue #1554).
    pub saves: Signal<u64>,
    /// The draft that the person has had before them on this page; None until the draft is asked for (issue #1853).
    pub seen_draft: Signal<Option<Seen>>,
}

impl Editing {
    /// The rights of the person on this item: those on the collection, narrowed by the item's row policies (issue #555).
    pub fn rights(&self, st: &AppState, info: &CollectionInfo) -> Rights {
        let item = (self.item_rights)().map(|(_, item)| item);
        Rights::of(st, &info.name).on_item(item.unwrap_or_default())
    }

    /// The state of the page now, which the rights on the item are read in; it does not draw its reader anew.
    fn moment(&self, st: &AppState) -> Moment {
        (*st.item_reload.peek(), *self.saves.peek())
    }

    /// May the person change the item as it is stored now? None until the rights are read after the last save or reload (issue #1554).
    fn may_change_now(&self, st: &AppState, info: &CollectionInfo) -> Option<bool> {
        let now = ((st.item_reload)(), (self.saves)());
        known_rights::may_change(Rights::of(st, &info.name), (self.item_rights)(), now)
    }
}

/// The working state of a page that shows the item `id` (none: a new one), before anything is loaded.
fn use_editing(id: Option<Key>) -> Editing {
    Editing {
        form: use_signal(HashMap::new),
        initial: use_signal(HashMap::new),
        loaded: use_signal(|| None::<Item>),
        item_id: use_signal(|| id),
        error: use_signal(String::new),
        busy: use_signal(|| false),
        problems: use_signal(problems::Problems::new),
        confirm: use_signal(|| false),
        item_rights: use_signal(|| None),
        saves: use_signal(|| 0),
        seen_draft: use_signal(|| None),
    }
}

/// Load the item (or the defaults) into the form: once, and again when the item changed behind the form. A load the person did not
/// ask for keeps what they typed (issue #802).
fn use_item(st: AppState, info: CollectionInfo, ed: Editing) -> Resource<Result<(), Refused>> {
    // The reload the form shows: a load for another one was asked for (a version put back, a draft published).
    let shown = use_hook(|| Rc::new(Cell::new(None::<u64>)));
    use_resource(move || {
        let (info, shown) = (info.clone(), shown.clone());
        async move {
            let reload = (st.item_reload)();
            let asked = shown.replace(Some(reload)) != Some(reload);
            load::read_into(st, &info, ed, asked).await
        }
    })
}

#[component]
pub fn ItemPage(collection: String, id: Option<Key>) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let Some(info) = schema.collection(&collection).cloned() else {
        return rsx! { NotFound { title: t!("not-found-collection-title"), text: t!("common-there-is-no-collection-called", collection = isolate(&collection)) } };
    };
    let ed = use_editing(id);
    let load = use_item(st, info.clone(), ed);
    use_unsaved(st, ed);
    use_save_shortcut(st, info.clone(), ed);
    let (info_rel, schema_rel) = (info.clone(), schema.clone());
    let relations = use_resource(move || {
        relation_choices::relation_options(st, info_rel.clone(), schema_rel.clone())
    });
    match &*load.read() {
        None => return rsx! { Loader {} },
        // An item that is not there (it was deleted, or the address is wrong) gets its own page, not the red line (issue #262).
        Some(Err(e)) if e.code == headla_wire::answer::RESOURCE_NOT_FOUND => {
            return rsx! { NotFound { title: t!("not-found-item-title"), text: t!("not-found-item-text") } };
        }
        Some(Err(e)) => return rsx! { ErrorAlert { text: e.message.clone() } },
        _ => {}
    }
    use_person_default(id.is_none() && !info.is_single, relations, load, ed);
    let loading = relations.read().is_none();
    let rel_opts = relations.read().clone().unwrap_or_default().options;
    let rights = ed.rights(&st, &info);
    let read_only = !rights.saves((ed.item_id)().is_some(), info.is_single);
    // The count of changes is worked out once here and handed to the chip and to the buttons, so the two cannot drift apart.
    let count = changes::changed(&info, &ed.form.read(), &ed.initial.read()).len();
    rsx! {
        ItemHead { info: info.clone(), item: (ed.loaded)(), ed, count }
        DraftNotice { info: info.clone(), ed }
        if !(ed.error)().is_empty() {
            div { style: "margin-bottom:1rem", ErrorAlert { text: (ed.error)() } }
        }
        if read_only { ReadOnlyNotice { info: info.clone(), deletes: rights.delete && (ed.item_id)().is_some() } }
        ItemFields { info: info.clone(), ed, options: rel_opts, loading, read_only }
        DeleteQuestion { info, ed }
    }
}

/// Changes that are not saved: leaving asks first (the shell asks), and the page is clean again when it goes.
fn use_unsaved(st: AppState, ed: Editing) {
    use_effect(move || {
        let changed = *ed.form.read() != *ed.initial.read();
        let mut unsaved = st.unsaved;
        if *unsaved.peek() != changed {
            unsaved.set(changed);
        }
    });
    use_drop(move || {
        let mut unsaved = st.unsaved;
        unsaved.set(false);
    });
}

/// A new item starts with the signed-in person where a field says so (issue #317), once, and as an initial value: it is not a change.
fn use_person_default(
    wants_person: bool,
    relations: Resource<relation_choices::Choices>,
    load: Resource<Result<(), Refused>>,
    ed: Editing,
) {
    let started = use_hook(|| Rc::new(Cell::new(false)));
    use_effect(move || {
        let (Some(choices), true) = (relations.read().clone(), load.read().is_some()) else {
            return;
        };
        if !wants_person || started.replace(true) {
            return;
        }
        let (mut form, mut initial) = (ed.form, ed.initial);
        for (field, own) in choices.mine {
            if form.peek().get(&field).is_none_or(String::is_empty) {
                form.write().insert(field.clone(), own.clone());
                initial.write().insert(field, own);
            }
        }
    });
}

/// The fields of the item: the writing column, and the rail of details beside it on a wide window (issue #495). The one fieldset is
/// disabled as a whole for a person who may only read the item.
#[component]
fn ItemFields(
    info: CollectionInfo,
    ed: Editing,
    options: HashMap<String, Offered>,
    /// The choices of the relation fields are still on their way: a list shows that it loads, in the height it has when they are there.
    loading: bool,
    read_only: bool,
) -> Element {
    let new = (ed.item_id)().is_none() && !info.is_single;
    live::use_sync(info.clone(), ed);
    let live = live::current(&info, ed);
    let (main, rail) = rows::by_place(rows::drawn(&info, &info, &live, (new, read_only)));
    // A form whose fields all go to the rail has one card, the whole width of the writing column, not an empty card beside a narrow one.
    let (main, rail) = if main.is_empty() {
        (rail, vec![])
    } else {
        (main, rail)
    };
    let has_rail = !rail.is_empty();
    // Which fields differ from the saved text, found once for the whole form and not for each field.
    let changed = changes::changed(&info, &ed.form.read(), &ed.initial.read());
    rsx! {
        // A new item starts in its first field (issue #315).
        fieldset { class: "item-card", disabled: read_only, "data-loading": if loading { "true" } else { "false" }, "data-start": if (ed.item_id)().is_none() { "field" } else { "" },
            div { class: if has_rail { "item-layout has-rail" } else { "item-layout" },
                div { class: "card item-main", "data-testid": "item-main",
                    ItemArea { fields: main, rail: false, info: info.clone(), ed, options: options.clone(), changed: changed.clone(), new, read_only }
                }
                if has_rail {
                    div { class: "card item-details", role: "group", "aria-label": t!("items-item-details"), "data-testid": "item-details",
                        ItemArea { fields: rail, rail: true, info: info.clone(), ed, options, changed, new, read_only }
                    }
                }
            }
        }
    }
}

/// The question before the item is deleted.
#[component]
fn DeleteQuestion(info: CollectionInfo, ed: Editing) -> Element {
    let st = use_context::<AppState>();
    let mut confirm = ed.confirm;
    if !confirm() {
        return rsx! {};
    }
    let title = t!("items-item-delete-this-item", noun = info.one());
    rsx! {
        Confirm { title, text: t!("items-item-it-will-be-removed-for"),
            confirm_label: t!("common-delete"), on_confirm: move |_| actions::delete(st, info.clone(), ed), on_close: move |_| confirm.set(false) }
    }
}
