//! The page of all results of the global search (`/admin/search?search=…`): the same search as the dialog, with up to 20 hits of each
//! collection, as wide as the page. The text is kept in the address (without a new history entry), so a reload or Back shows the same search;
//! the clear button of the box empties both. [`show`] opens the page with a text, also when the page is open already (the dialog's "All
//! results" on this page): the page then takes the new text, as it reads the address only when it is first drawn.

use super::super::components::asked::use_asked;
use super::super::components::hits::Hits;
use super::super::logic::{query_of, text_of};
use crate::app::state::AppState;
use crate::components::icons;
use crate::components::PageHead;
use crate::i18n::{isolate, t};
use crate::platform::{history, location};
use dioxus::prelude::*;
use headla_core::items::search::terms;

/// The hits of each collection the page shows (the most the server gives).
const ON_PAGE: usize = headla_core::search::everywhere::MOST_PER_COLLECTION;

/// The last text [`show`] was asked for, with its turn (a new turn for every call, so the same text asked twice is asked again).
static WANTED: GlobalSignal<(u32, String)> = Signal::global(|| (0, String::new()));

/// The text [`show`] was asked for while the page left open asked "Discard your changes?": the page takes it when the person discards them and
/// it opens; "Keep editing" forgets it ([`use_forget_unanswered`]), so a later way to the page (Back) reads its address.
static WAITING: GlobalSignal<Option<String>> = Signal::global(|| None);

/// Open the page of all results with `text` in its box and in the address.
pub fn show(st: AppState, text: String) {
    let here = crate::router::Route::Search(super::super::Route::Results);
    st.navigate(here.clone());
    if *st.route.peek() != here {
        // A page with unsaved changes asks first: the text waits for the answer, and the address of the page left open keeps its own.
        *WAITING.write() = st.leaving.peek().is_some().then_some(text);
        return;
    }
    *WAITING.write() = None;
    history::replace(&format!("{}{}", location::path(), query_of(&text)));
    let turn = WANTED.peek().0.wrapping_add(1);
    *WANTED.write() = (turn, text);
}

/// Forget the text that waited for the question once it is answered without opening the page ("Keep editing"). The header's search button
/// calls it, as it is on every page.
pub fn use_forget_unanswered() {
    let st = use_context::<AppState>();
    use_effect(move || {
        let asking = st.leaving.read().is_some();
        let here = matches!(*st.route.read(), crate::router::Route::Search(_));
        if !asking && !here && WAITING.peek().is_some() {
            *WAITING.write() = None;
        }
    });
}

/// The text the page opens with: the one that waited for the question (also put in the address), else the address's.
fn first_text() -> String {
    match WAITING.write().take() {
        Some(text) => {
            history::replace(&format!("{}{}", location::path(), query_of(&text)));
            text
        }
        None => text_of(&location::search()),
    }
}

#[component]
pub fn ResultsPage() -> Element {
    let first = use_hook(first_text);
    let asked = use_asked(ON_PAGE, first);
    // A text asked for while the page is open: the turn seen when the page was drawn is already in its box (from the address).
    let drawn = use_hook(|| WANTED.peek().0);
    use_effect(move || {
        let (turn, text) = WANTED.read().clone();
        if turn != drawn {
            asked.type_text(text);
        }
    });
    let found = asked.found.read().clone();
    let typed = asked.typed.read().clone();
    let words = terms(&found.text);
    let ask = move |text: String| {
        history::replace(&format!("{}{}", location::path(), query_of(&text)));
        asked.type_text(text);
    };
    rsx! {
        PageHead { icon: "search", title: t!("search-results-title"), subtitle: t!("search-results-about") }
        div { class: if typed.is_empty() { "input-icon search-page-box" } else { "input-icon has-clear search-page-box" },
            {icons::icon("search", 16)}
            input {
                class: "input",
                "aria-label": t!("search-dialog-label"),
                placeholder: t!("search-dialog-placeholder"),
                "data-testid": "search-page-input",
                value: "{typed}",
                oninput: move |e| ask(e.value()),
            }
            if !typed.is_empty() {
                button {
                    class: "search-clear icon-tip",
                    r#type: "button",
                    "aria-label": t!("search-page-clear"),
                    "data-testid": "search-page-clear",
                    onclick: move |_| {
                        ask(String::new());
                        crate::platform::focus::focus_selector("[data-testid=search-page-input]");
                    },
                    {icons::icon("x", 16)}
                }
            }
        }
        if let Some(error) = found.error.clone() {
            p { class: "search-note", role: "alert", "{error}" }
        } else if !found.groups.is_empty() {
            div { class: "card search-page-card", "data-align-with": ".search-page-box",
                Hits { groups: found.groups.clone(), terms: words, on_open: move |_| {} }
            }
        } else if !found.text.trim().is_empty() {
            p { class: "search-note dimmed", role: "status", "data-testid": "search-nothing", {t!("search-dialog-nothing", text = isolate(found.text.trim()))} }
        }
    }
}
