//! The draft of an item on its page (issue #26): changes that are saved and not live. While an item has one, a notice says who saved it and which
//! fields it changes to what (issue #1936), says when somebody changed it since the person looked (issue #1853), and offers to load it into the form, to publish it (the API serves it from then on), or to throw it away (after asking).
//! All of it is only for a person who may change the item (issue #545). The server shows the draft to no one else, so
//! the page asks for it only then, and after a save only once the rights are read again: a refused request is a failed authorization
//! in the security log (issue #1554).

use super::draft_links::use_link_names;
use super::draft_values::DraftValues;
use super::seen_draft::use_seen_in_panel;
use super::values::to_text;
use super::Editing;
use crate::app::state::{AppState, CollectionInfo};
use crate::components::Confirm;
use crate::features::items::known_rights::when_known;
use crate::features::items::versions::{
    api, held_back, labels_of, say_changed, Change, Seen, UnreadFields,
};
use crate::features::users::{api as users_api, called};
use crate::i18n::{isolate, isolate_each, t};
use dioxus::prelude::*;
use headla_core::items::revisions::DRAFT_CHANGED;
use headla_core::Key;
use headla_wire::users::User;
use headla_wire::versions::Draft;
use serde_json::Value;
use std::collections::HashMap;

/// The form with the fields of the draft put in (the fields the collection has; the rest of the form stays as it is).
pub fn with_draft(
    info: &CollectionInfo,
    form: &HashMap<String, String>,
    draft: &Value,
) -> HashMap<String, String> {
    let mut out = form.clone();
    for (key, value) in draft.as_object().into_iter().flatten() {
        if let Some(f) = info.fields.iter().find(|f| &f.field == key) {
            out.insert(key.clone(), to_text(f, value));
        }
    }
    out
}

/// The fields a draft changes, by their labels as the versions beside it name them.
pub fn fields_of(d: &Draft, info: Option<&CollectionInfo>) -> String {
    isolate_each(&labels_of(&d.data, info))
}

/// Who saved a draft, as the list of people calls them; "" when the draft names nobody.
fn saved_by(people: &[User], d: &Draft) -> String {
    d.user
        .as_deref()
        .map(|id| called(people, id))
        .unwrap_or_default()
}

/// Who saved a draft and which `fields` it changes, each on a line of its own. A line that would name nobody or nothing is left out: the person
/// may see none of the fields (issue #1884), or the people are not read yet.
fn about(by: String, fields: String) -> Vec<String> {
    let who = (!by.is_empty()).then(|| t!("items-draft-saved-by", who = isolate(&by)));
    let what = (!fields.is_empty()).then(|| t!("items-draft-changes", fields = fields));
    who.into_iter().chain(what).collect()
}

/// Make the page load the item again (after a publish): the form shows what is live.
fn reload(st: AppState) {
    let mut item_reload = st.item_reload;
    item_reload.set(item_reload() + 1);
    st.bump();
}

/// Say why a publish was refused: for a draft that was changed, what to do; the notice beside it says more.
fn say_refused(st: AppState, why: String) {
    if why == DRAFT_CHANGED {
        say_changed(st);
    } else {
        st.notify(why, true);
    }
}

/// Put the draft live in the version that was `seen` (the API serves it from then on) and load the item again. When it is refused, the draft may
/// be another one by now, so it is asked for again.
fn publish(st: AppState, name: String, id: Key, seen: i64) {
    spawn(async move {
        match api::publish(st, &name, id, seen).await {
            Ok(_) => {
                st.notify(t!("items-draft-published"), false);
                reload(st);
            }
            Err(e) => {
                say_refused(st, e);
                st.bump();
            }
        }
    });
}

/// Throw the draft away.
fn discard(st: AppState, name: String, id: Key) {
    spawn(async move {
        match api::discard_draft(st, &name, id).await {
            Ok(()) => {
                st.notify(t!("items-draft-discarded"), false);
                st.bump();
            }
            Err(e) => st.notify(e, true),
        }
    });
}

/// The notice of the draft, for a person who may change the item the page shows.
#[component]
pub fn DraftNotice(info: CollectionInfo, ed: Editing) -> Element {
    let st = use_context::<AppState>();
    match (ed.item_id)() {
        Some(id) if ed.rights(&st, &info).change => rsx! { SavedDraft { info, ed, id } },
        _ => rsx! {},
    }
}

/// Ask for the draft of the item, and show the notice when there is one.
#[component]
fn SavedDraft(info: CollectionInfo, ed: Editing, id: Key) -> Element {
    let st = use_context::<AppState>();
    let asked = info.clone();
    let found = use_resource(move || {
        let info = asked.clone();
        async move {
            let _ = (st.version)();
            if !when_known(ed.may_change_now(&st, &info)).await {
                return Ok(None);
            }
            let found = api::draft(st, &info.name, id).await?;
            let mut seen = ed.seen_draft;
            if seen.peek().is_none() {
                seen.set(Some(Seen::of(found.clone())));
            }
            Ok::<_, String>(found)
        }
    });
    use_seen_in_panel(st, ed);
    let users = use_resource(move || users_api::to_name(st));
    let seen = (ed.seen_draft)().unwrap_or_default();
    let draft = found.read().clone().and_then(Result::ok).flatten();
    let draft = draft.map(|draft| seen.newest(draft));
    let names = use_link_names(&info, draft.as_ref());
    // Nobody is named before the people are read.
    let (Some(draft), Some(people)) = (draft, users.read().clone()) else {
        return rsx! {};
    };
    let changed = seen.change(&draft);
    let about = about(saved_by(&people, &draft), fields_of(&draft, Some(&info)));
    rsx! {
        div { class: "card draft-notice", role: "status", "data-testid": "draft-notice",
            div { class: "draft-text",
                strong { {t!("items-draft-unpublished-changes")} }
                for line in about { span { class: "dimmed small", "{line}" } }
                if changed.is_none() { DraftValues { info: info.clone(), draft: draft.clone(), names: names.clone(), testid: "draft-values" } }
                UnreadFields { draft: draft.clone(), changed, testid: "draft-hidden" }
                if let Some(what) = changed { span { class: "warn-note", "data-testid": "draft-changed", {what.text()} } }
            }
            DraftActions { info, ed, id, draft, changed, reading: names.is_none() }
        }
    }
}

/// Load the draft into the form, publish it, or throw it away (after asking). A draft that was `changed` by somebody else has to be loaded first: Publish
/// waits until then, looks so, and a press says what to do (it stays on the Tab order). It waits too while the names of its links are `reading`.
#[component]
fn DraftActions(
    info: CollectionInfo,
    ed: Editing,
    id: Key,
    draft: Draft,
    changed: Option<Change>,
    reading: bool,
) -> Element {
    let st = use_context::<AppState>();
    let mut confirming = use_signal(|| false);
    let version = draft.version;
    let (publish_name, discard_name) = (info.name.clone(), info.name.clone());
    let load = move |_| {
        let mut form = ed.form;
        let merged = with_draft(&info, &form.peek(), &draft.data);
        form.set(merged);
        let mut seen = ed.seen_draft;
        seen.set(Some(Seen::of(Some(draft.clone()))));
    };
    let publish_seen = move |_| {
        if !held_back(st, changed, reading) {
            publish(st, publish_name.clone(), id, version);
        }
    };
    let waits = changed.is_some() || reading;
    rsx! {
        div { class: "draft-actions",
            button { class: "btn btn-default", r#type: "button", "data-testid": "draft-load", onclick: load, {t!("items-draft-load")} }
            button { class: if waits { "btn btn-filled is-waiting" } else { "btn btn-filled" }, r#type: "button", "aria-disabled": if waits { "true" } else { "false" },
                "data-testid": "draft-publish", onclick: publish_seen, {t!("items-draft-publish")} }
            button { class: "btn btn-danger", r#type: "button", "data-testid": "draft-discard", onclick: move |_| confirming.set(true), {t!("items-draft-discard")} }
        }
        if confirming() {
            Confirm {
                title: t!("items-draft-discard-question"), text: t!("items-draft-discard-text"), confirm_label: t!("items-draft-discard"),
                on_confirm: move |_| { confirming.set(false); discard(st, discard_name.clone(), id); }, on_close: move |_| confirming.set(false),
            }
        }
    }
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
