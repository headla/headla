//! The toolbar above the items table: search, and adding a filter.

use super::chips::FilterChips;
use super::linked::use_relations;
use super::panel::FilterPanel;
use super::View;
use crate::app::state::CollectionInfo;
use crate::components::icons;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// How long typing in the search box pauses before the list is asked (milliseconds).
const PAUSE: u32 = 250;

#[component]
fn Search(view: View, nouns: String) -> Element {
    let View {
        mut search,
        mut page,
        ..
    } = view;
    // What is in the box now; the list follows it when the typing pauses (a request for each key would be seven for "release").
    let mut typed = use_signal(move || search.peek().clone());
    let mut typing = use_signal(|| 0u32);
    let has_text = !typed().is_empty();
    rsx! {
        div { class: if has_text { "input-icon has-clear" } else { "input-icon" },
            {icons::icon("search", 16)}
            input {
                class: "input",
                // The hint is a plain "Search articles"; the tooltip names a day in the order the search reads it (issue #292), so a typed
                // day is not a guess.
                placeholder: t!("items-content-search-items", nouns = nouns.clone()),
                title: t!("items-content-search-day-help", day = isolate(&crate::api::day_hint())),
                "aria-label": t!("items-content-search-items", nouns = nouns),
                "data-testid": "search",
                value: "{typed}",
                oninput: move |e| {
                    let text = e.value();
                    typed.set(text.clone());
                    let turn = *typing.peek() + 1;
                    typing.set(turn);
                    spawn(async move {
                        gloo_timers::future::TimeoutFuture::new(PAUSE).await;
                        // Only the last key of a burst asks; the answer to an earlier one would be stale.
                        if *typing.peek() == turn && *search.peek() != text {
                            search.set(text);
                            page.set(1);
                        }
                    });
                },
            }
            if has_text {
                // One press removes the search: the box empties, the list is asked again and the focus stays in the box.
                button {
                    class: "search-clear icon-tip",
                    r#type: "button",
                    "aria-label": t!("items-content-clear-search"),
                    "data-testid": "search-clear",
                    onclick: move |_| {
                        let turn = *typing.peek() + 1;
                        typing.set(turn);
                        typed.set(String::new());
                        if !search.peek().is_empty() {
                            search.set(String::new());
                            page.set(1);
                        }
                        crate::platform::focus::focus_selector("[data-testid=search]");
                    },
                    {icons::icon("x", 16)}
                }
            }
        }
    }
}

#[component]
pub fn Toolbar(info: CollectionInfo, view: View) -> Element {
    let open = use_signal(|| false);
    let mut editing = use_signal(|| None::<usize>);
    let relations = use_relations(&info, view);
    let mut shown = open;
    rsx! {
        div { class: "dt-filters",
            Search { view, nouns: info.many() }
            FilterPanel { info: info.clone(), view, relations: relations.clone(), open, editing }
            FilterChips { view, info: info.clone(), relations, on_edit: move |i: usize| { editing.set(Some(i)); shown.set(true); } }
        }
    }
}
