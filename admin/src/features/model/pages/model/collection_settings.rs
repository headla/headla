//! The collection settings card: icon and colour, description, how items are labelled, the language its long texts are searched in
//! (issue #293) and, for a UUID collection, its ID type. A person who may only read the data model reads it with every field disabled and
//! no Save (issue #546).

use super::actions;
use super::search_language;
use crate::app::state::{AppState, CollectionInfo};
use crate::components::lucide::LookPicker;
use crate::components::{SelectField, TextField};
use crate::features::model::id_types;
use crate::i18n::t;
use dioxus::prelude::*;

/// What the card edits, one signal for each setting.
#[derive(Clone, Copy, PartialEq)]
struct Fields {
    icon: Signal<String>,
    color: Signal<String>,
    description: Signal<String>,
    label: Signal<String>,
    title_field: Signal<String>,
    singular: Signal<String>,
    plural: Signal<String>,
    group: Signal<String>,
    sort: Signal<String>,
    id_type: Signal<String>,
    search_language: Signal<String>,
}

/// The settings of `info` as the card starts them.
fn use_fields(info: &CollectionInfo) -> Fields {
    Fields {
        icon: use_signal(|| info.icon.clone()),
        color: use_signal(|| info.color.clone()),
        description: use_signal(|| info.description.clone()),
        label: use_signal(|| info.label.clone()),
        // What names the items now, as the panel says it (the one the collection has, else the first short text), so the setting and the panel agree.
        title_field: use_signal(|| info.label_field().unwrap_or_default()),
        singular: use_signal(|| info.singular.clone()),
        plural: use_signal(|| info.plural.clone()),
        group: use_signal(|| info.group.clone()),
        sort: use_signal(|| info.sort.to_string()),
        id_type: use_signal(|| info.id_type.clone()),
        search_language: use_signal(|| search_language::chosen(&info.search_language)),
    }
}

/// What may name the items: the first short text, or any field.
fn label_options(info: &CollectionInfo) -> Vec<(String, String)> {
    let first = (
        String::new(),
        t!("model-model-first-text-field").to_string(),
    );
    std::iter::once(first)
        .chain(
            info.fields
                .iter()
                .map(|f| (f.field.clone(), f.field.clone())),
        )
        .collect()
}

/// Save the settings of the collection `coll`; the ID type and the search language are sent only when they changed from `was`.
fn save(st: AppState, coll: String, f: Fields, was: &(String, String)) {
    let id_type = (*f.id_type.read() != was.0).then(|| f.id_type.read().clone());
    let language = (*f.search_language.read() != was.1).then(|| f.search_language.read().clone());
    actions::save_settings(
        st,
        coll,
        ((f.icon)(), (f.color)()),
        ((f.description)(), (f.label)()),
        ((f.title_field)(), (f.group)(), (f.sort)()),
        ((f.singular)(), (f.plural)()),
        (id_type, language),
    );
}

#[component]
pub fn CollectionSettings(info: CollectionInfo, locked: bool) -> Element {
    let st = use_context::<AppState>();
    let f = use_fields(&info);
    let was = (
        info.id_type.clone(),
        search_language::chosen(&info.search_language),
    );
    let coll = info.name.clone();
    rsx! {
        div { class: "card", "data-testid": "collection-settings",
            h3 { class: "card-title", {t!("model-model-collection-settings")} }
            fieldset { class: "read-only-form", disabled: locked,
                SettingsGrid { info: info.clone(), f, locked }
            }
            if !locked {
                div { class: "row end", style: "margin-top:1rem",
                    button { class: "btn btn-filled", "data-testid": "collection-settings-save", onclick: move |_| save(st, coll.clone(), f, &was),
                        {t!("model-model-save-settings")}
                    }
                }
            }
        }
    }
}

/// Where the collection stands in the sidebar: its folder and its place. Not for the files, which have a section of their own (issue #1895).
#[component]
fn SidebarPlace(group: Signal<String>, sort: Signal<String>) -> Element {
    let (mut group, mut sort) = (group, sort);
    rsx! {
        TextField { label: t!("model-model-sidebar-folder"), value: group(), testid: "collection-group", max_length: 60,
            description: t!("model-model-sidebar-folder-help"), oninput: move |v| group.set(v) }
        TextField { label: t!("model-model-sidebar-order"), value: sort(), testid: "collection-sort", kind: "number",
            description: t!("model-model-sidebar-order-help"), oninput: move |v| sort.set(v) }
    }
}

/// The fields of the card, two to a row; the search language is full width unless the ID type select stands beside it, so no row is
/// left half empty. Both selects with a default ("First text field", "Any language") list it as a choice: no clear button, one text
/// colour (review of #293).
#[component]
fn SettingsGrid(info: CollectionInfo, f: Fields, locked: bool) -> Element {
    let Fields {
        mut icon,
        mut color,
        mut description,
        mut label,
        mut title_field,
        mut singular,
        mut plural,
        mut id_type,
        mut search_language,
        ..
    } = f;
    let switch = id_types::can_switch(&info.id_type);
    rsx! {
        div { class: "grid-2", style: "margin-top:0.75rem",
            div { class: "span-2",
                div { class: "label", style: "margin-bottom:0.375rem", {t!("common-icon-and-colour")} }
                LookPicker { icon: icon(), color: color(), on_icon: move |n| icon.set(n), on_color: move |c| color.set(c) }
            }
            TextField { label: t!("common-label"), value: label(), testid: "collection-label", max_length: 100,
                placeholder: info.title(), description: t!("model-model-what-admin-calls-this-collection"),
                oninput: move |v| label.set(v) }
            TextField { label: t!("model-model-item-name"), value: singular(), testid: "collection-singular", max_length: 40,
                placeholder: info.one_plain(), description: t!("model-model-item-name-help"), oninput: move |v| singular.set(v) }
            TextField { label: t!("model-model-items-name"), value: plural(), testid: "collection-plural", max_length: 40,
                placeholder: info.many_plain(), description: t!("model-model-items-name-help"), oninput: move |v| plural.set(v) }
            SelectField { label: t!("model-model-label-items-by"), value: title_field(), options: label_options(&info), onchange: move |v| title_field.set(v),
                description: t!("model-model-shown-wherever-item-of-this"), default_option: true }
            if info.of_project() {
                SidebarPlace { group: f.group, sort: f.sort }
            }
            div { class: "span-2", TextField { label: t!("common-description"), value: description(), oninput: move |v| description.set(v) } }
            div { class: if switch { "grid-cell" } else { "span-2" },
                SelectField { label: t!("model-model-search-language"), value: search_language(), options: search_language::options(&info.search_language),
                    testid: "collection-search-language", onchange: move |v| search_language.set(v),
                    description: t!("model-model-search-language-help"), default_option: true }
            }
            // A UUID collection can switch between a random and a time-ordered key; only new items get the new kind (issue #286).
            if switch {
                SelectField { label: t!("model-model-id-type"), value: id_type(), options: id_types::switch_options(&info.id_type),
                    required: !locked, testid: "collection-id-type", onchange: move |v| id_type.set(v),
                    description: t!("model-model-id-type-switch-help") }
            }
        }
    }
}
