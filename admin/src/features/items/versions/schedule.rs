//! The changes set for an item (right panel): the list (a time, what it does, and how it ended), a button to cancel one that has not run, and the form
//! to set one (`schedule_form`). The server checks the person's grants when the change is set and again when it runs, and a change that cannot run
//! ends as failed with the reason.
//! The panel draws this section only for a person who may change the item; the server refuses the list to anyone else (issues #545, #1554).

use super::api;
use super::history::moment;
use super::schedule_form::ScheduleForm;
use crate::app::state::AppState;
use crate::components::{Loader, MomentText};
use crate::features::items::known_rights;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::Key;
use headla_wire::versions::Schedule;

/// What a schedule does, in words.
pub fn what(s: &Schedule) -> String {
    match (
        s.action.as_str(),
        s.changes.get("status").and_then(|v| v.as_str()),
    ) {
        ("publish", _) => t!("items-versions-publishes-the-draft"),
        (_, Some(value)) => t!("items-versions-sets-status", value = isolate(value)),
        _ => t!("items-versions-changes-fields"),
    }
}

/// Does the schedule wait to publish another version of the draft than `now`, the one there is (None: there is no draft)?
fn is_outdated(s: &Schedule, now: Option<i64>) -> bool {
    s.state == "pending" && s.action == "publish" && s.draft_version != now
}

/// How a schedule is now, in words; `draft` is the version of the draft there is.
pub fn state_text(s: &Schedule, draft: Option<i64>) -> String {
    match (s.state.as_str(), s.error.as_deref()) {
        _ if is_outdated(s, draft) => t!("items-versions-draft-changed"),
        ("pending", _) => t!("items-versions-waiting"),
        ("done", _) => t!("items-versions-done"),
        ("cancelled", _) => t!("items-versions-cancelled"),
        (_, Some(why)) => t!("items-versions-failed-because", reason = isolate(why)),
        _ => t!("items-versions-failed"),
    }
}

/// `rights` are those on the item, with the version of the data they were read at: the list is asked for only when they are of now (issue #1554).
#[component]
pub fn Schedules(collection: String, id: Key, rights: Signal<known_rights::Read<u64>>) -> Element {
    let st = use_context::<AppState>();
    let info = st
        .schema
        .read()
        .as_ref()
        .and_then(|s| s.collection(&collection).cloned());
    let list = super::use_list(&collection, rights, move |coll| async move {
        let all = api::schedules(st, &coll, id).await?;
        Ok((all, api::draft(st, &coll, id).await?))
    });
    let Some(info) = info else { return rsx! {} };
    let (all, draft) = match list.read().clone() {
        None => return rsx! { section { class: "aside-section", Loader {} } },
        Some(Err(_)) => return rsx! {},
        Some(Ok(found)) => found,
    };
    let version = draft.as_ref().map(|d| d.version);
    rsx! {
        section { class: "aside-section", "data-testid": "aside-schedules",
            h3 { class: "aside-heading", {t!("items-versions-scheduled-changes")} }
            if all.is_empty() { p { class: "dimmed small", {t!("items-versions-nothing-scheduled")} } }
            ul { class: "versions-list", "data-testid": "schedules-list",
                for s in all.iter() {
                    li { key: "{s.id}",
                        span { class: "version-n", "{what(s)}" }
                        span { class: "dimmed small", MomentText { first: moment(&s.run_at) } " · {state_text(s, version)}" }
                        if s.state == "pending" {
                            CancelButton { collection: collection.clone(), id, schedule: s.id }
                        }
                    }
                }
            }
            ScheduleForm { info, id, draft }
        }
    }
}

/// The button that cancels a change that has not run.
#[component]
fn CancelButton(collection: String, id: Key, schedule: i64) -> Element {
    let st = use_context::<AppState>();
    rsx! {
        button {
            class: "btn btn-default btn-sm", r#type: "button", "data-testid": "cancel-schedule-{schedule}",
            onclick: move |_| {
                let coll = collection.clone();
                spawn(async move { st.report(api::cancel(st, &coll, id, schedule).await, &t!("items-versions-cancelled-now")); });
            },
            {t!("common-cancel")}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_schedule_says_what_it_does_and_how_it_ended() {
        let s = |action: &str, state: &str, error: Option<&str>, changes| Schedule {
            id: 1,
            run_at: String::new(),
            action: action.into(),
            changes,
            draft_version: (action == "publish").then_some(7),
            user: None,
            state: state.into(),
            error: error.map(String::from),
        };
        assert_eq!(
            what(&s("publish", "pending", None, json!({}))),
            "Publishes the draft"
        );
        assert_eq!(
            what(&s("change", "pending", None, json!({"status": "archived"}))),
            "Sets the status to archived"
        );
        assert_eq!(
            state_text(&s("publish", "pending", None, json!({})), Some(7)),
            "Waiting"
        );
        // Issue #1853: the draft was saved again, or is gone; a change of fields has nothing to do with it.
        for now in [Some(8), None] {
            let said = state_text(&s("publish", "pending", None, json!({})), now);
            assert!(said.starts_with("Will not be published"), "{said}");
            let change = state_text(&s("change", "pending", None, json!({})), now);
            assert_eq!(change, "Waiting");
        }
        assert_eq!(
            state_text(&s("publish", "failed", Some("no draft"), json!({})), None),
            "Failed: no draft"
        );
        let done = state_text(&s("publish", "done", None, json!({})), None);
        assert_eq!(done, "Done");
    }
}
