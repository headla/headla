//! Renaming a key (issue #2), from the settings of a collection and from the dialog of a field: the new key, how long the old key
//! keeps working, a first step that shows what the rename touches (relations, roles, row policies) and a second that makes it.
//! A change to the key or the days starts over at the first step, so what is confirmed is what was shown.

use crate::app::state::AppState;
use crate::components::{ErrorAlert, TextField};
use crate::features::model::api as model_api;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::model::rename::MOST_ALIAS_DAYS;
use headla_wire::model::Impact;

/// The lists of an answer (`impact`): (heading, lines) for each list that has lines.
pub fn impact_lists(impact: &Impact) -> Vec<(String, Vec<String>)> {
    [
        (t!("model-model-relations"), &impact.relations),
        (t!("model-model-roles-with-access"), &impact.grants),
        (
            t!("model-model-columns-roles-may-use"),
            &impact.column_grants,
        ),
        (t!("common-row-policies"), &impact.row_policies),
        (t!("model-model-also"), &impact.other),
    ]
    .into_iter()
    .filter(|(_, lines)| !lines.is_empty())
    .map(|(heading, lines)| (heading, lines.clone()))
    .collect()
}

/// The days typed, as a number of days the server accepts.
pub fn days_of(text: &str) -> Result<u32, String> {
    text.trim()
        .parse::<u32>()
        .ok()
        .filter(|d| *d <= MOST_ALIAS_DAYS)
        .ok_or_else(|| {
            t!(
                "model-model-days-is-whole-number-from",
                MOST_ALIAS_DAYS = MOST_ALIAS_DAYS
            )
        })
}

/// What the rename touches, as the lists the server sent.
#[component]
fn ImpactView(answer: Impact) -> Element {
    rsx! {
        div { class: "stack", role: "status", "data-testid": "rename-impact",
            p { style: "margin:0", {t!("model-model-this-rename-changes-following-nothing")} }
            for (heading, lines) in impact_lists(&answer) {
                div { key: "{heading}",
                    div { class: "label", "{heading}" }
                    ul { class: "small", style: "margin:0.25rem 0 0; padding-left:1.25rem",
                        for line in lines { li { key: "{line}", "{line}" } }
                    }
                }
            }
        }
    }
}

/// Rename the collection `collection`, or its field `field`. `on_done` gets the new key once it is made.
#[component]
pub fn RenameKey(
    collection: String,
    field: Option<String>,
    on_done: EventHandler<String>,
) -> Element {
    let st = use_context::<AppState>();
    let mut to = use_signal(String::new);
    let mut days = use_signal(|| "30".to_string());
    let mut shown = use_signal(|| None::<Impact>);
    let mut error = use_signal(String::new);
    let noun = if field.is_some() {
        t!("model-rename-noun-field")
    } else {
        t!("model-rename-noun-collection")
    };
    let target = (collection.clone(), field.clone());
    let mut ask = move |preview: bool| {
        let (target, new, text) = (target.clone(), to().trim().to_string(), days());
        let alias_days = match days_of(&text) {
            Ok(d) => d,
            Err(e) => return error.set(e),
        };
        spawn(async move {
            let at = (target.0.as_str(), target.1.as_deref());
            match model_api::rename(st, at, (&new, alias_days), preview).await {
                Ok(answer) if preview => {
                    error.set(String::new());
                    shown.set(Some(answer.impact));
                }
                Ok(_) => {
                    st.notify(
                        t!("model-model-renamed-to", new = crate::i18n::isolate(&new)),
                        false,
                    );
                    st.reload_schema().await;
                    on_done.call(new);
                }
                Err(e) => {
                    shown.set(None);
                    error.set(e);
                }
            }
        });
    };
    let mut again = ask.clone();
    rsx! {
        div { class: "stack", "data-testid": "rename-section",
            h3 { class: "card-title", style: "margin:0", {t!("model-model-rename-key")} }
            p { class: "dimmed small", style: "margin:0",
                {t!("model-model-key-is-name-of-in", noun = noun)}
            }
            div { class: "grid-2",
                TextField { label: t!("model-model-new-key"), value: to(), placeholder: "new_key", testid: "rename-to",
                    description: t!("model-model-lowercase-letters-digits-and-underscores-2"),
                    oninput: move |v| { to.set(v); shown.set(None); } }
                TextField { label: t!("model-model-old-key-keeps-working-for"), value: days(), kind: "number", testid: "rename-days",
                    description: t!("model-model-days-help"),
                    oninput: move |v| { days.set(v); shown.set(None); } }
            }
            if !error().is_empty() { ErrorAlert { text: error() } }
            if let Some(answer) = shown() { ImpactView { answer } }
            div { class: "row",
                button { class: "btn btn-default", r#type: "button", "data-testid": "rename-preview",
                    disabled: to().trim().is_empty(), onclick: move |_| ask(true), {t!("model-model-show-what-changes")} }
                if shown().is_some() {
                    button { class: "btn btn-filled", r#type: "button", "data-testid": "rename-confirm", onclick: move |_| again(false), {t!("model-model-rename", noun = noun)} }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "rename_tests.rs"]
mod tests;
