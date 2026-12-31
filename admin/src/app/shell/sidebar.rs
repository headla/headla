//! The left sidebar (issues #280, #313 and #343): the collections under Content (with the folders a project makes), Files in a
//! section of its own (issue #1847), the pages of daily work (Users, Activity) under Manage and, at the bottom, one entry, Settings, for the
//! pages that set the project up (the Settings hub lists them). Content, Files, Manage and each folder have a heading that closes and opens it
//! (a button with `aria-expanded`, reached with Tab and worked with Enter or Space), the closed ones are remembered per person, and the group of the page that is
//! open is opened when the person goes there. Collapsed to icons, it has no headings and shows everything, with a tooltip with the label.

use super::groups::{self, Folder, CONTENT, FILES, FILES_HEADING, MAIN, MAIN_HEADING};
use super::nav::{allowed, entry_of, first_allowed, in_sidebar, is_daily};
use crate::app::state::{prefs, AppState, CollectionInfo, Schema};
use crate::components::icons;
use crate::components::lucide::CollectionIcon;
use crate::components::Loader;
use crate::features::{files, users};
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;

/// What is saved of the sidebar: the headings that are closed.
const GROUPS_KEY: &str = "nav-groups";

#[component]
fn NavItem(
    target: Route,
    icon: Element,
    label: String,
    #[props(default)] count: Option<i64>,
    /// Is it the page that is open (by default: the page this leads to is)?
    #[props(default)]
    active: Option<bool>,
    testid: String,
) -> Element {
    let st = use_context::<AppState>();
    let active = active.unwrap_or_else(|| st.route().section() == target.section());
    let href = target.path();
    rsx! {
        a {
            class: if active { "nav-link active" } else { "nav-link" },
            "data-testid": "{testid}",
            title: "{label}",
            href: "{href}",
            onclick: move |e: MouseEvent| {
                e.prevent_default();
                st.navigate(target.clone());
            },
            {icon}
            span { class: "nav-label", "{label}" }
            if let Some(n) = count {
                span { class: "nav-count", "{n}" }
            }
        }
    }
}

/// A heading that closes and opens what is under it: a group, or a folder of collections (`sub`).
#[component]
fn Section(
    id: String,
    label: String,
    closed: Signal<Vec<String>>,
    #[props(default)] sub: bool,
    children: Element,
) -> Element {
    let st = use_context::<AppState>();
    let mut closed = closed;
    let open = groups::is_open(&closed.read(), &id, st.shell.read().nav_collapsed);
    let list = format!("nav-group-{id}");
    let toggle_id = id.clone();
    rsx! {
        div { class: if sub { "nav-group sub" } else { "nav-group" }, "data-testid": "nav-group-{id}",
            button {
                class: "nav-group-head", r#type: "button", "aria-expanded": "{open}", "aria-controls": "{list}",
                "data-testid": "nav-toggle-{id}",
                onclick: move |_| {
                    let next = groups::toggled(&closed.peek(), &toggle_id);
                    closed.set(next);
                },
                {icons::icon("chevron-down", 14)}
                span { class: "nav-group-label", "{label}" }
            }
            div { id: "{list}", class: "nav-group-items", hidden: !open, {children} }
        }
    }
}

/// The links of some collections.
#[component]
fn CollectionLinks(collections: Vec<CollectionInfo>, schema: Schema) -> Element {
    rsx! {
        for c in collections.iter() {
            NavItem {
                key: "{c.name}",
                target: Route::list_of(&c.name),
                icon: rsx! { CollectionIcon { name: c.name.clone(), icon: c.icon.clone(), color: c.color.clone() } },
                label: c.title(),
                count: if c.is_single { None } else { schema.counts.get(&c.name).copied() },
                testid: format!("nav-{}", c.name),
            }
        }
    }
}

#[component]
fn Collections(closed: Signal<Vec<String>>) -> Element {
    let st = use_context::<AppState>();
    let Some(s) = st.schema.read().clone() else {
        return rsx! { Loader {} };
    };
    rsx! {
        Section { id: CONTENT.to_string(), label: t!("common-content"), closed,
            for folder in groups::folders(&s.collections) {
                CollectionFolder { key: "{folder.name.unwrap_or_default()}", folder: owned(&folder), schema: s.clone(), closed }
            }
            if groups::folders(&s.collections).is_empty() {
                div { class: "dimmed small", style: "padding:0.25rem 0.75rem", {t!("common-no-collections-yet")} }
            }
        }
    }
}

/// Files, in a section of its own after Content: it belongs to Headla and not to the project (issue #1847). Absent for a person who may
/// not read the files.
#[component]
fn FilesSection(closed: Signal<Vec<String>>) -> Element {
    let st = use_context::<AppState>();
    if !groups::shows_files(|need| st.may(need)) {
        return rsx! {};
    }
    let schema = st.schema.read().clone();
    let own = schema
        .as_ref()
        .and_then(|s| s.collection(headla_core::files::COLLECTION))
        .cloned();
    let (icon, color, label) = own.as_ref().map_or_else(
        || (String::new(), String::new(), t!("files-collection-name")),
        |c| (c.icon.clone(), c.color.clone(), c.title()),
    );
    let count = schema.and_then(|s| s.counts.get(headla_core::files::COLLECTION).copied());
    rsx! {
        Section { id: FILES.to_string(), label: crate::i18n::text(FILES_HEADING, &[]), closed,
            NavItem {
                target: Route::Files(files::Route::Library),
                icon: rsx! { CollectionIcon { name: headla_core::files::COLLECTION.to_string(), icon, color } },
                label, count, testid: "nav-files".to_string(),
            }
        }
    }
}

/// A folder as the component takes it (it owns its collections).
#[derive(Clone, PartialEq)]
struct OwnedFolder {
    name: Option<String>,
    collections: Vec<CollectionInfo>,
}

fn owned(f: &Folder) -> OwnedFolder {
    OwnedFolder {
        name: f.name.map(String::from),
        collections: f.collections.iter().map(|c| (*c).clone()).collect(),
    }
}

/// The collections on their own, or a folder of them with its heading.
#[component]
fn CollectionFolder(folder: OwnedFolder, schema: Schema, closed: Signal<Vec<String>>) -> Element {
    match folder.name {
        None => rsx! { CollectionLinks { collections: folder.collections, schema } },
        Some(name) => rsx! {
            Section { id: groups::folder_id(&name), label: name.clone(), closed, sub: true,
                CollectionLinks { collections: folder.collections, schema }
            }
        },
    }
}

/// The headings the page that is open is under (see `groups::headings_of`).
fn headings_now(st: AppState) -> Vec<String> {
    let schema = st.schema.read();
    let collections = schema.as_ref().map(|s| s.collections.as_slice());
    let section = st.route().section();
    let mut ids = groups::headings_of(&section, collections.unwrap_or(&[]));
    if is_daily(&section) {
        ids.push(MAIN.to_string());
    }
    ids
}

#[component]
pub fn Sidebar() -> Element {
    let st = use_context::<AppState>();
    // The management pages the person may use: those of daily work here, the others in the Settings hub (issue #544: what their pages need).
    let may = allowed(|need: &crate::router::Need| st.may(need));
    let daily = in_sidebar(&may);
    let first = first_allowed(&may);
    let key = prefs::key(st, GROUPS_KEY);
    let mut closed = use_signal(move || prefs::load::<Vec<String>>(&key).unwrap_or_default());
    // Going to a page opens its group, and what is closed is remembered.
    use_effect(move || {
        let here = headings_now(st);
        let now = closed.peek().clone();
        let next = groups::opened_for(&now, &here);
        if next != now {
            closed.set(next);
        }
    });
    use_effect(move || prefs::save(&prefs::key(st, GROUPS_KEY), &*closed.read()));
    rsx! {
        nav { class: "navbar", "aria-label": t!("shell-sidebar-main"), "data-testid": "app-navbar",
            Collections { closed }
            FilesSection { closed }
            // The pages of daily work, each for those who may use it (issue #343).
            if !daily.is_empty() {
                Section { id: MAIN.to_string(), label: crate::i18n::text(MAIN_HEADING, &[]), closed,
                    div { class: "nav-daily", "data-testid": "nav-daily",
                        for e in daily {
                            NavItem {
                                key: "{e.testid}", target: (e.route)(), icon: icons::icon(e.icon.0, e.icon.1),
                                label: crate::i18n::text(e.label, &[]), testid: e.testid.to_string(),
                            }
                        }
                    }
                }
            }
            // The phone's header has no room for the appearance button, so the drawer leads to the text size and the font (issue #269).
            div { class: "nav-phone-only",
                NavItem {
                    target: Route::Users(users::Route::Account), icon: icons::icon("monitor", 18), label: t!("shell-sidebar-appearance"),
                    testid: "nav-appearance", active: false,
                }
            }
            // One entry for the pages that set the project up, for those who may use any of them (issue #313).
            if let Some(first) = first {
                div { class: "nav-spacer", "aria-hidden": "true" }
                NavItem {
                    target: (first.route)(), icon: icons::icon("settings", 18), label: t!("common-settings"), testid: "nav-hub",
                    active: entry_of(&st.route().section()).is_some(),
                }
            }
        }
    }
}
