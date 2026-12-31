//! The dialog of the global search (issue #29): a search box on top and the hits under it, grouped by collection. It follows the WAI-ARIA
//! "Combobox" pattern with a listbox popup inside a modal dialog: the focus stays in the box, the first hit is chosen as soon as the hits
//! show, Arrow Down and Arrow Up choose another (`aria-activedescendant`, going round at the ends), Enter opens the chosen hit (nothing while
//! the hits of a newer text are still coming), Escape, a click outside or the close button of a phone closes the dialog, and the focus goes
//! back to what had it before.

use super::super::logic::{chosen, opened, step, targets};
use super::super::pages::results;
use super::asked::{use_asked, Asked};
use super::hits::{option_id, Hits};
use crate::app::state::AppState;
use crate::components::icons;
use crate::components::{dialog_keys, Kbd};
use crate::i18n::{isolate, t};
use crate::platform::focus::{focus_selector, remember};
use dioxus::prelude::*;
use headla_core::items::search::terms;

/// The hits of each collection the dialog shows.
const IN_DIALOG: usize = 5;
const ID: &str = "search-dialog";

/// What the box does with a key: move the choice, open the chosen hit; true when the key was taken.
fn on_key(
    st: AppState,
    key: &Key,
    asked: Asked,
    mut active: Signal<Option<usize>>,
    close: EventHandler<()>,
) -> bool {
    let found = asked.found.peek().clone();
    let routes = targets(&found.groups);
    match key {
        Key::ArrowDown | Key::ArrowUp => {
            let now = chosen(*active.peek(), routes.len());
            let next = step(now, routes.len(), *key == Key::ArrowDown);
            active.set(next);
            if let Some(i) = next {
                crate::platform::scroll::keep_in_view("search-hits", &option_id(i));
            }
            true
        }
        Key::Enter => {
            let typed = asked.typed.peek().clone();
            if let Some(Some(r)) = opened(*active.peek(), routes.len(), &found.text, &typed)
                .and_then(|i| routes.get(i).cloned())
            {
                close.call(());
                st.navigate(r);
            }
            true
        }
        _ => false,
    }
}

/// The box of the dialog, the popup's combobox, with a close button on a phone (where Escape is out of reach).
#[component]
fn SearchBox(asked: Asked, active: Signal<Option<usize>>, on_close: EventHandler<()>) -> Element {
    let st = use_context::<AppState>();
    let found = asked.found.read().clone();
    let count = targets(&found.groups).len();
    let descendant = chosen(active(), count).map(option_id);
    rsx! {
        div { class: "input-icon search-dialog-box",
            {icons::icon("search", 18)}
            input {
                class: "input",
                role: "combobox",
                "aria-label": t!("search-dialog-label"),
                "aria-expanded": if count > 0 { "true" } else { "false" },
                "aria-controls": "search-hits",
                "aria-autocomplete": "list",
                "aria-activedescendant": descendant,
                placeholder: t!("search-dialog-placeholder"),
                autocomplete: "off",
                "data-testid": "search-input",
                value: "{asked.typed}",
                oninput: move |e| {
                    active.set(None);
                    asked.type_text(e.value());
                },
                onkeydown: move |e| {
                    if on_key(st, &e.key(), asked, active, on_close) {
                        e.prevent_default();
                    }
                },
            }
            button {
                class: "btn btn-subtle icon-btn search-close",
                r#type: "button",
                "aria-label": t!("common-close"),
                "data-testid": "search-close",
                onclick: move |_| on_close.call(()),
                {icons::icon("x", 18)}
            }
        }
    }
}

/// What the dialog shows under its box: why the search failed, the hits, that nothing was found, or what can be typed.
#[component]
fn Body(asked: Asked, active: Signal<Option<usize>>, on_close: EventHandler<()>) -> Element {
    let found = asked.found.read().clone();
    let text = found.text.trim().to_string();
    let count = targets(&found.groups).len();
    rsx! {
        div { class: "search-dialog-body",
            if let Some(error) = found.error.clone() {
                p { class: "search-note", role: "alert", "{error}" }
            } else if count > 0 {
                Hits { groups: found.groups.clone(), terms: terms(&found.text), active: chosen(active(), count), listbox: true, on_open: move |_| on_close.call(()) }
            } else if !text.is_empty() {
                p { class: "search-note dimmed", role: "status", "data-testid": "search-nothing", {t!("search-dialog-nothing", text = isolate(&text))} }
            } else {
                p { class: "search-note dimmed", {t!("search-dialog-hint")} }
            }
        }
    }
}

/// The foot of the dialog: the keys it takes and, once something is typed, the way to the page of all results.
#[component]
fn Foot(asked: Asked, on_close: EventHandler<()>) -> Element {
    let st = use_context::<AppState>();
    let typed = !asked.typed.read().trim().is_empty();
    rsx! {
        div { class: "search-dialog-foot dimmed small",
            span { Kbd { "↑" } Kbd { "↓" } " " {t!("search-dialog-to-move")} }
            span { Kbd { {t!("search-key-enter")} } " " {t!("search-dialog-to-open")} }
            span { Kbd { {t!("search-key-escape")} } " " {t!("search-dialog-to-close")} }
            if typed {
                button {
                    class: "btn btn-light search-dialog-all",
                    r#type: "button",
                    "data-testid": "search-all",
                    onclick: move |_| {
                        let text = asked.typed.peek().clone();
                        on_close.call(());
                        results::show(st, text);
                    },
                    {t!("search-dialog-all-results")}
                }
            }
        }
    }
}

#[component]
pub fn Spotlight(on_close: EventHandler<()>) -> Element {
    let asked = use_asked(IN_DIALOG, String::new());
    let active = use_signal(|| None::<usize>);
    let before = use_hook(remember);
    use_drop(move || before.restore());
    use_hook(move || {
        spawn(async move {
            gloo_timers::future::sleep(std::time::Duration::ZERO).await;
            focus_selector("[data-testid=search-input]");
        });
    });
    rsx! {
        div { class: "overlay search-overlay", onclick: move |_| on_close.call(()),
            div {
                id: ID,
                class: "modal search-dialog",
                role: "dialog",
                "aria-modal": "true",
                "aria-label": t!("search-dialog-label"),
                "data-testid": "search-dialog",
                onclick: move |e| e.stop_propagation(),
                onkeydown: move |e| dialog_keys(&e, ID, on_close),
                SearchBox { asked, active, on_close }
                Body { asked, active, on_close }
                Foot { asked, on_close }
            }
        }
    }
}
