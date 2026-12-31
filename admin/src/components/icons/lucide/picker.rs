//! The icon picker and the colour picker of a collection, two components of their own (issue #281) that `LookPicker` puts together: the icon
//! picker is a preview, a short list of suggestions and a searchable grid of Lucide icons with categories; the colour picker is a small palette
//! and a typed colour.

use super::colors::{name_of, normalize, PALETTE};
use super::icon::{name_or_default, tint, Lucide};
use super::loaded_icons;
use crate::components::{Opt, Select};
use crate::i18n::{t, text};
use dioxus::prelude::*;

/// Most icons shown at once (search to narrow the rest down).
const SHOWN: usize = 96;

/// The icons that collections most often have: shown first, before the rest of the set, until a search or a category narrows it down.
pub const SUGGESTED: [&str; 12] = [
    "file-text",
    "users",
    "image",
    "shopping-cart",
    "calendar",
    "tag",
    "folder",
    "settings",
    "book-open",
    "mail",
    "map-pin",
    "star",
];

/// The names to show: the suggestions that the set has, then the others, at most `most` in all.
pub fn suggested_first(found: &[String], has: impl Fn(&str) -> bool, most: usize) -> Vec<String> {
    let first: Vec<String> = SUGGESTED
        .iter()
        .filter(|n| has(n))
        .map(|n| n.to_string())
        .collect();
    first
        .iter()
        .cloned()
        .chain(found.iter().filter(|n| !first.contains(n)).cloned())
        .take(most)
        .collect()
}

#[component]
fn IconOption(name: String, on: bool, on_pick: EventHandler<String>) -> Element {
    rsx! {
        button {
            class: if on { "icon-option icon-tip on" } else { "icon-option icon-tip" },
            r#type: "button",
            role: "option",
            "aria-selected": if on { "true" } else { "false" },
            "aria-label": "{name}",
            "data-testid": "icon-option-{name}",
            onclick: {
                let n = name.clone();
                move |_| on_pick.call(n.clone())
            },
            Lucide { name: name.clone(), size: 20 }
        }
    }
}

#[component]
fn IconGrid(selected: String, on_pick: EventHandler<String>) -> Element {
    let mut query = use_signal(String::new);
    let mut category = use_signal(String::new);
    let set = loaded_icons();
    let Some(set) = set else {
        return rsx! { div { class: "loader" } };
    };
    let cat = category();
    let mut names = set.search(&query(), (!cat.is_empty()).then_some(cat.as_str()), SHOWN);
    let plain = query().trim().is_empty() && cat.is_empty();
    if plain {
        names = suggested_first(&names, |n| set.get(n).is_some(), SHOWN);
    }
    rsx! {
        div { class: "icon-picker", "data-testid": "icon-picker",
            div { class: "icon-tools",
                input {
                    class: "input",
                    r#type: "search",
                    placeholder: t!("components-lucide-search-icons", count = set.count()),
                    "aria-label": t!("components-lucide-search-icons-2"),
                    "data-testid": "icon-search",
                    value: "{query}",
                    oninput: move |e| query.set(e.value()),
                }
                Select {
                    value: cat.clone(),
                    options: std::iter::once(Opt::new("", t!("components-lucide-all-categories")))
                        .chain(set.categories().iter().map(|c| Opt::new(c, c)))
                        .collect::<Vec<_>>(),
                    aria_label: t!("components-lucide-icon-category"),
                    testid: "icon-category",
                    class: "w-200",
                    onchange: move |v: String| category.set(v),
                }
            }
            div { class: "icon-grid", role: "listbox", "aria-label": t!("components-lucide-icons"),
                for n in names.iter() {
                    IconOption { key: "{n}", name: n.clone(), on: *n == selected, on_pick }
                }
                if names.is_empty() { p { class: "dimmed", style: "grid-column:1/-1", {t!("components-lucide-no-icon-matches")} } }
            }
        }
    }
}

#[component]
fn ColorChoices(color: String, on_pick: EventHandler<String>) -> Element {
    let mut custom = use_signal(String::new);
    let bad = !custom().is_empty() && normalize(&custom()).is_none();
    rsx! {
        div { class: "color-row", role: "radiogroup", "aria-label": t!("common-colour"),
            button {
                class: if color.is_empty() { "swatch none icon-tip on" } else { "swatch none icon-tip" },
                r#type: "button", role: "radio", "aria-checked": if color.is_empty() { "true" } else { "false" },
                "aria-label": t!("components-lucide-no-colour"), "data-testid": "color-none",
                onclick: move |_| on_pick.call(String::new()),
            }
            for (label, hex) in PALETTE.map(|(l, h)| (text(l, &[]), h)) {
                button {
                    key: "{hex}",
                    class: if color.eq_ignore_ascii_case(hex) { "swatch icon-tip on" } else { "swatch icon-tip" },
                    style: "background:{hex}",
                    r#type: "button", role: "radio",
                    "aria-checked": if color.eq_ignore_ascii_case(hex) { "true" } else { "false" },
                    "aria-label": "{label}", "data-testid": "color-{hex}",
                    onclick: move |_| on_pick.call(hex.to_string()),
                }
            }
            input {
                class: if bad { "input color-hex invalid" } else { "input color-hex" },
                placeholder: t!("components-lucide-custom-colour-hint"),
                "aria-label": t!("components-lucide-custom-colour"),
                "data-testid": "color-custom",
                value: "{custom}",
                oninput: move |e| {
                    custom.set(e.value());
                    if let Some(c) = normalize(&e.value()) { on_pick.call(c); }
                },
            }
        }
    }
}

/// The name of an icon as words a person reads: `file-text` is "File text", `folder` is "Folder".
pub fn words(name: &str) -> String {
    let spaced = name.replace('-', " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The preview of the icon in its colour, its name, and the grid (opened on demand).
#[component]
pub fn IconPicker(
    icon: String,
    #[props(default)] color: String,
    on_icon: EventHandler<String>,
) -> Element {
    let mut open = use_signal(|| false);
    let name = words(&name_or_default(&icon));
    let style = tint(&color);
    rsx! {
        div { class: "look", "data-testid": "icon-picker-box",
            div { class: "look-head",
                span { class: "coll-tile", style: "{style}", "data-testid": "look-preview", Lucide { name: icon.clone(), size: 22 } }
                div { class: "grow", style: "font-weight:600", "data-testid": "look-icon-name", "{name}" }
                button {
                    class: "btn btn-default", r#type: "button", "aria-expanded": if open() { "true" } else { "false" },
                    "data-testid": "icon-picker-open",
                    onclick: move |_| open.set(!open()),
                    if open() { {t!("components-lucide-close-icons")} } else { {t!("components-lucide-choose-icon")} }
                }
            }
            if open() {
                IconGrid { selected: icon.clone(), on_pick: move |n: String| { on_icon.call(n); } }
            }
        }
    }
}

/// The palette and a typed colour, and the name of the colour that is chosen.
#[component]
pub fn ColorPicker(color: String, on_color: EventHandler<String>) -> Element {
    let colour_name = name_of(&color).unwrap_or_else(|| color.clone());
    rsx! {
        div { class: "look", "data-testid": "color-picker-box",
            ColorChoices { color: color.clone(), on_pick: move |c: String| on_color.call(c) }
            div { class: "dimmed small", "data-testid": "look-colour-name",
                if colour_name.is_empty() { {t!("components-lucide-no-colour")} } else { "{colour_name}" }
            }
        }
    }
}

/// The icon picker and the colour picker together.
#[component]
pub fn LookPicker(
    icon: String,
    color: String,
    on_icon: EventHandler<String>,
    on_color: EventHandler<String>,
) -> Element {
    rsx! {
        div { class: "look", "data-testid": "look-picker",
            IconPicker { icon, color: color.clone(), on_icon }
            ColorPicker { color, on_color }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn the_suggestions_come_first_once_and_the_rest_follow() {
        let found = all(&["activity", "file-text", "zap", "users"]);
        let has = |n: &str| matches!(n, "file-text" | "users" | "tag");
        assert_eq!(
            suggested_first(&found, has, 10),
            ["file-text", "users", "tag", "activity", "zap"]
        );
        assert_eq!(suggested_first(&found, has, 2), ["file-text", "users"]);
        assert!(suggested_first(&[], |_| false, 5).is_empty());
        // The chosen icon is named in words, never by its key (review of #509: the box read "folder").
        assert_eq!(words("folder"), "Folder");
        assert_eq!(words("file-text"), "File text");
        assert_eq!(words(""), "");
    }
}
