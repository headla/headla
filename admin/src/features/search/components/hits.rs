//! The hits of a search, grouped by collection: a heading with the collection's name and how many were found, then each hit as a link row
//! with the collection's icon, its title and, when another field matched, the line around the match, and an arrow at its end. The words
//! found are marked (`<mark>`) as the server matched them (`headla_core::items::search::segments`). In the dialog the list is a listbox the
//! input moves through (`active`); on the page, plain links.

use super::super::logic::targets;
use crate::app::state::AppState;
use crate::components::icons;
use crate::components::lucide::{CollectionIcon, Lucide};
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::items::search::segments;
use headla_wire::search::{Group, Hit};

/// The id of the hit at `i` (the input names it as its active option).
pub fn option_id(i: usize) -> String {
    format!("search-hit-{i}")
}

/// A text with the parts that match a term in `<mark>`.
#[component]
fn Marked(text: String, terms: Vec<String>, #[props(default)] class: String) -> Element {
    rsx! {
        span { class: "{class}",
            for (i, (part, hit)) in segments(&text, &terms).into_iter().enumerate() {
                if hit { mark { key: "{i}", "{part}" } } else { span { key: "{i}", "{part}" } }
            }
        }
    }
}

/// The heading of a group: the collection's name, and how many of its items were found.
#[component]
fn GroupHead(name: String, shown: usize, matching: i64) -> Element {
    rsx! {
        div { class: "search-group-head", role: "presentation",
            span { class: "search-group-name", "{name}" }
            span { class: "search-group-count dimmed small",
                if matching > shown as i64 {
                    {t!("search-hits-some-of", shown = shown, all = matching)}
                } else {
                    {t!("search-hits-all", all = matching)}
                }
            }
        }
    }
}

/// The icon of a hit: its collection's icon in its colour, or a file's icon for a collection the schema does not list.
#[component]
fn HitIcon(collection: String) -> Element {
    let st = use_context::<AppState>();
    let info = st
        .schema
        .read()
        .as_ref()
        .and_then(|s| s.collection(&collection).cloned());
    match info {
        Some(info) => {
            rsx! { CollectionIcon { name: info.name.clone(), icon: info.icon.clone(), color: info.color.clone() } }
        }
        None => rsx! { span { class: "coll-icon", Lucide { name: "file".to_string(), size: 18 } } },
    }
}

/// One hit: a link row to its item. `listbox` makes it an option of the dialog's list, `chosen` the one Enter opens.
#[component]
fn HitRow(
    i: usize,
    hit: Hit,
    collection: String,
    to: Option<Route>,
    terms: Vec<String>,
    chosen: bool,
    listbox: bool,
    on_open: EventHandler<()>,
) -> Element {
    let st = use_context::<AppState>();
    let href = to.as_ref().map(|r| r.path()).unwrap_or_default();
    rsx! {
        a {
            id: "{option_id(i)}",
            class: if chosen { "search-hit active" } else { "search-hit" },
            role: if listbox { "option" } else { "listitem" },
            "aria-selected": if listbox { Some(if chosen { "true" } else { "false" }) } else { None },
            tabindex: if listbox { "-1" } else { "0" },
            href: "{href}",
            "data-testid": "search-hit",
            onclick: move |e: MouseEvent| {
                e.prevent_default();
                if let Some(r) = to.clone() {
                    on_open.call(());
                    st.navigate(r);
                }
            },
            HitIcon { collection }
            span { class: "search-hit-text",
                Marked { class: "search-hit-title", text: hit.title.clone(), terms: terms.clone() }
                if let Some(line) = hit.snippet.clone() {
                    Marked { class: "search-hit-line dimmed small", text: line, terms }
                }
            }
            span { class: "search-hit-go", "aria-hidden": "true", {icons::icon("chevron-right", 16)} }
        }
    }
}

/// The groups of hits. `on_open` hears a hit chosen with the mouse (the page then follows its link); `listbox` makes the list the popup of the
/// dialog's input, with the hit at `active` marked as the chosen one.
#[component]
pub fn Hits(
    groups: Vec<Group>,
    terms: Vec<String>,
    #[props(default)] active: Option<usize>,
    #[props(default)] listbox: bool,
    on_open: EventHandler<()>,
) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone();
    let name_of = move |c: &str| {
        schema
            .as_ref()
            .and_then(|s| s.collection(c).cloned())
            .map_or_else(|| crate::app::state::built_in_title(c), |i| i.title())
    };
    let routes = targets(&groups);
    // Each group with the places of its hits in the one list the arrow keys move through.
    let mut rows = Vec::new();
    let mut first = 0;
    for g in &groups {
        rows.push((g.clone(), first..first + g.hits.len()));
        first += g.hits.len();
    }
    rsx! {
        div { id: "search-hits", class: "search-hits", role: if listbox { "listbox" } else { "list" }, "aria-label": t!("search-hits-label"), "data-testid": "search-hits",
            for (g, at) in rows {
                div { key: "{g.collection}", class: "search-group", role: "presentation", "data-testid": "search-group-{g.collection}",
                    GroupHead { name: name_of(&g.collection), shown: g.hits.len(), matching: g.matching }
                    for (h, i) in g.hits.iter().cloned().zip(at) {
                        HitRow { key: "{i}", i, hit: h, collection: g.collection.clone(), to: routes.get(i).cloned().flatten(), terms: terms.clone(), chosen: active == Some(i), listbox, on_open }
                    }
                }
            }
        }
    }
}
