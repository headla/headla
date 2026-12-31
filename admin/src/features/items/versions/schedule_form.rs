//! The form that sets a change of an item for a time (right panel): publish the draft, or unpublish by setting the status field to a value that means
//! unpublished. A publish is for the draft that the person has seen (issue #1853): when somebody changed it, the form waits until it was loaded.

use super::api;
use super::history::{labels_of, moment};
use super::{Change, Seen, UnreadFields};
use crate::app::state::{AppState, CollectionInfo, FieldInfo};
use crate::components::{DateTimeInput, ErrorAlert, MomentText, Opt, Select};
use crate::features::items::pages::item::{use_link_names, DraftValues};
use crate::i18n::{isolate, isolate_each, t};
use dioxus::prelude::*;
use headla_core::Key;
use headla_wire::versions::{Draft, NewSchedule};
use serde_json::json;

/// The field that says whether an item is live: a field called `status` with a list of choices.
pub fn status_field(info: &CollectionInfo) -> Option<&FieldInfo> {
    info.fields
        .iter()
        .find(|f| f.field == "status" && !f.choices.is_empty())
}

/// What the form sends for the moment typed (`2026-12-01T09:00`, in UTC) and the way chosen: `publish` of the version `seen` of the draft, which
/// the form shows, or `unpublish:<value>`.
pub fn request(at: &str, how: &str, seen: Option<i64>) -> Option<NewSchedule> {
    let run_at = format!("{}:00Z", at.trim());
    if at.trim().len() != 16 {
        return None;
    }
    match how.strip_prefix("unpublish:") {
        Some(value) if !value.is_empty() => Some(NewSchedule {
            run_at,
            action: "change".into(),
            changes: Some(json!({"status": value})),
            draft_version: None,
        }),
        None if how == "publish" => Some(NewSchedule {
            run_at,
            action: "publish".into(),
            changes: None,
            draft_version: seen,
        }),
        _ => None,
    }
}

/// Which draft a publish that is set now is for: when it was saved and what it changes, as far as the person may see it, or that there is none.
fn draft_text(draft: Option<&Draft>, info: &CollectionInfo) -> String {
    let Some(d) = draft else {
        return t!("items-versions-no-draft");
    };
    let when = isolate(&moment(&d.updated_at));
    let fields = isolate_each(&labels_of(&d.data, Some(info)));
    if fields.is_empty() {
        return t!("items-versions-draft-saved-on", when = when);
    }
    t!(
        "items-versions-draft-to-publish",
        when = when,
        fields = fields
    )
}

/// The draft that the form describes and publishes, when the panel has read `draft`: the one the page shows when the panel's is from before it, as it
/// is after a save of the person until the panel has read again (issue #1936).
fn newest(draft: Option<Draft>, seen: Option<&Seen>) -> Option<Draft> {
    draft.map(|draft| match seen {
        Some(seen) => seen.newest(draft),
        None => draft,
    })
}

/// What of the draft the person has not `seen` on the item page (None there: no page shows one).
fn unseen(draft: Option<&Draft>, seen: Option<&Seen>) -> Option<Change> {
    draft.and_then(|draft| seen?.change(draft))
}

/// Has the page to be told of the draft `found`: is something of it unseen, and is it not the version the page was `told` of last?
fn is_news(found: Option<&Draft>, seen: Option<&Seen>, told: Option<i64>) -> bool {
    unseen(found, seen).is_some() && found.map(|d| d.version) != told
}

/// The panel can read the draft later than the page did. When it finds one that the page has not shown, everything is read again, so the notice
/// says that the draft was changed and offers the new one. Once for each version: it stays unseen until the person loads it.
fn use_tell_page(st: AppState, found: Option<Draft>) {
    let mut told = use_signal(|| None);
    use_effect(use_reactive!(|(found,)| {
        if is_news(found.as_ref(), st.seen_draft.read().as_ref(), *told.peek()) {
            told.set(found.map(|d| d.version));
            st.bump();
        }
    }));
}

/// Say that a changed draft has to be loaded before it is published: one message, however often it is said while it is on screen. It is short, so on a
/// phone it fits over the bar at the top; what was changed stands beside the button.
pub fn say_changed(st: AppState) {
    st.notify_once(t!("items-draft-load-first"), true);
}

/// Does a publish have to wait, because the draft was `changed` or while the names of what it links to are `reading`? Then it says why.
pub fn held_back(st: AppState, changed: Option<Change>, reading: bool) -> bool {
    match changed {
        Some(_) => say_changed(st),
        None if reading => st.notify_once(t!("items-draft-links-reading"), true),
        None => return false,
    }
    true
}

/// The ways a change can go: publish the draft, or set the status field to one of its values.
fn ways(info: &CollectionInfo) -> Vec<Opt> {
    let mut ways = vec![Opt::new("publish", t!("items-versions-publish-the-draft"))];
    if let Some(f) = status_field(info) {
        ways.extend(f.choices.iter().map(|c| {
            Opt::new(
                format!("unpublish:{c}"),
                t!(
                    "items-versions-set-status-to",
                    value = isolate(&f.value_text(c))
                ),
            )
        }));
    }
    ways
}

/// Set the change `new`, then clear the moment `at`, or say in `error` why not.
fn set_change(
    st: AppState,
    (coll, id): (String, Key),
    new: NewSchedule,
    (mut at, mut error): (Signal<String>, Signal<String>),
) {
    spawn(async move {
        match api::schedule(st, &coll, id, &new).await {
            Ok(_) => {
                error.set(String::new());
                at.set(String::new());
                st.notify(t!("items-versions-scheduled"), false);
            }
            Err(e) => error.set(e),
        }
        // Also after a refusal: the draft may be another one by now, and the form shows the new one.
        st.bump();
    });
}

/// The form that sets a change: what happens and when. A publish is for the draft the form describes.
#[component]
pub fn ScheduleForm(info: CollectionInfo, id: Key, draft: Option<Draft>) -> Element {
    let st = use_context::<AppState>();
    let (mut at, mut how, mut error) = (
        use_signal(String::new),
        use_signal(|| "publish".to_string()),
        use_signal(String::new),
    );
    let coll = info.name.clone();
    let draft = newest(draft, st.seen_draft.read().as_ref());
    let version = draft.as_ref().map(|d| d.version);
    let publishes = how() == "publish";
    let changed = unseen(draft.as_ref(), st.seen_draft.read().as_ref()).filter(|_| publishes);
    let names = use_link_names(&info, draft.as_ref());
    // The names of what the draft links to are still read.
    let reading = publishes && names.is_none();
    let waits = changed.is_some() || reading;
    // The time that was chosen, as the list of changes writes it.
    let chosen = request(&at(), "publish", None);
    let chosen = chosen
        .map(|new| rsx! { span { "data-testid": "schedule-at-moment", MomentText { first: moment(&new.run_at) } } });
    use_tell_page(st, draft.clone());
    let set = move |_| {
        if held_back(st, changed, reading) {
            error.set(String::new());
            return;
        }
        let Some(new) = request(&at(), &how(), version) else {
            error.set(t!("items-versions-choose-a-time"));
            return;
        };
        set_change(st, (coll.clone(), id), new, (at, error));
    };
    rsx! {
        div { class: "schedule-form",
            div { class: "field",
                label { class: "label", r#for: "schedule-how", {t!("items-versions-what-happens")} }
                Select { id: "schedule-how", value: how(), options: ways(&info), onchange: move |v: String| how.set(v), testid: "schedule-how", aria_label: t!("items-versions-what-happens") }
                if publishes { p { class: "dimmed small", "data-testid": "schedule-draft", {draft_text(draft.as_ref(), &info)} } }
                if let Some(draft) = draft.clone().filter(|_| publishes) {
                    if changed.is_none() { DraftValues { info: info.clone(), draft: draft.clone(), names, testid: "schedule-draft-values" } }
                    UnreadFields { draft, changed, testid: "schedule-draft-hidden" }
                }
                if let Some(what) = changed { p { class: "warn-note", "data-testid": "schedule-draft-changed", {what.text()} } }
            }
            div { class: "field",
                span { class: "label", {t!("items-versions-when")} }
                DateTimeInput { value: at(), zone: "UTC", zone_note: chosen, testid: "schedule-at", aria_label: t!("items-versions-when"), onchange: move |v: String| at.set(v) }
            }
            if !error().is_empty() { div { "data-testid": "schedule-error", ErrorAlert { text: error() } } }
            button { class: if waits { "btn btn-default is-waiting" } else { "btn btn-default" }, r#type: "button", "aria-disabled": if waits { "true" } else { "false" },
                "data-testid": "schedule-set", onclick: set, {t!("items-versions-schedule")} }
        }
    }
}

#[cfg(test)]
#[path = "schedule_form_tests.rs"]
mod tests;
