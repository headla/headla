//! The history of an item in the right panel: its latest entries of the activity log, each a button that opens the entry in the shared panel.

use crate::app::state::{ActiveRow, AppState, Rights};
use crate::components::{Loader, MomentText, StatusBadge};
use crate::features::activity;
use crate::features::activity::api as activity_api;
use crate::i18n::t;
use crate::i18n::{dates, env};
use dioxus::prelude::*;
use headla_core::Key;
use headla_wire::activity::Entry;
use headla_wire::tokens::ApiToken;
use headla_wire::users::User;

/// How many changes the history shows.
const HISTORY: usize = 10;

/// "2026-11-24T09:30:00.000Z" as a readable time.
fn when(entry: &Entry) -> String {
    dates::time(&entry.timestamp, &env()).unwrap_or_else(|| entry.timestamp.clone())
}

#[component]
pub fn History(collection: String, id: Key, back: Signal<Option<String>>) -> Element {
    let st = use_context::<AppState>();
    let entries = use_resource(move || {
        let coll = collection.clone();
        async move {
            let _ = (st.version)();
            // Who may not read the activity log is told so without a request that would be refused (issue #1554).
            if !Rights::reads(&st, "headla:activity") {
                return Ok(None);
            }
            let list = activity_api::history(st, &coll, id, HISTORY).await?;
            let (users, tokens) = activity::named_by(st, &list).await;
            Ok::<_, String>(Some((list, users, tokens)))
        }
    });
    let body = match &*entries.read() {
        None => rsx! { Loader {} },
        Some(Err(_) | Ok(None)) => {
            rsx! { p { class: "dimmed small", "data-testid": "history-closed", {t!("items-panel-history-is-not-available-to")} } }
        }
        Some(Ok(Some((list, _, _)))) if list.is_empty() => {
            rsx! { p { class: "dimmed small", {t!("items-panel-no-changes-yet")} } }
        }
        // An entry opens in the shared panel, the same one the Activity page shows (issue #512).
        Some(Ok(Some((list, users, tokens)))) => rsx! {
            ul { class: "aside-history",
                for a in list.iter() {
                    li { key: "{a.id}",
                        HistoryEntry { entry: a.clone(), users: users.clone(), tokens: tokens.clone(), back }
                    }
                }
            }
        },
    };
    rsx! {
        section { class: "aside-section", "data-testid": "aside-history",
            h3 { class: "aside-heading", {t!("items-panel-history")} }
            {body}
        }
    }
}

/// One change in the history: a button that opens the entry in the shared panel, the same one the Activity page shows (issue #512).
#[component]
fn HistoryEntry(
    entry: Entry,
    #[props(!optional)] users: Option<Vec<User>>,
    tokens: Vec<ApiToken>,
    back: Signal<Option<String>>,
) -> Element {
    let st = use_context::<AppState>();
    let row = activity::row_of(&entry, users.as_deref(), &tokens, st.schema.read().as_ref());
    let picked = st.active.read().as_ref().is_some_and(|r| r.id == row.id);
    let id = row.id.clone();
    rsx! {
        button {
            class: if picked { "aside-history-entry active" } else { "aside-history-entry" },
            r#type: "button",
            "data-testid": "history-entry",
            "data-id": "{id}",
            "aria-pressed": "{picked}",
            onclick: move |_| {
                let (mut active, mut back) = (st.active, back);
                back.set(Some(row.id.clone()));
                active.set(Some(ActiveRow { inline: true, ..ActiveRow::from(&row) }));
            },
            StatusBadge { code: entry.action.clone() }
            span { class: "dimmed small", MomentText { first: when(&entry) } }
        }
    }
}

/// Finds the history entry with this id, and no other element that shares the number (a table row, another list).
fn entry_selector(id: &str) -> String {
    format!("[data-testid=history-entry][data-id=\"{id}\"]")
}

/// The history entry the panel was opened from: when the panel lets go of it, the keyboard goes back to that entry.
pub fn use_return_focus() -> Signal<Option<String>> {
    let st = use_context::<AppState>();
    let mut back = use_signal(|| None::<String>);
    use_effect(move || {
        if st.active.read().is_none() {
            if let Some(id) = back.write().take() {
                crate::platform::focus::focus_selector(&entry_selector(&id));
            }
        }
    });
    back
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_goes_back_to_the_history_entry_and_no_other_element_with_that_id() {
        assert_eq!(
            entry_selector("42"),
            "[data-testid=history-entry][data-id=\"42\"]"
        );
    }

    #[test]
    fn timestamps_are_shown_in_the_readers_format() {
        let at = |timestamp: &str| Entry {
            id: 1,
            action: "update".into(),
            user: None,
            timestamp: timestamp.into(),
            collection: "c".into(),
            item: "1".into(),
            ip_address: None,
            user_agent: None,
            request_id: None,
            before: None,
            after: None,
        };
        assert_eq!(
            when(&at("2026-11-24T09:30:15.123Z")),
            "24 Nov 2026 at 09:30 UTC"
        );
        assert_eq!(when(&at("")), "");
    }
}
