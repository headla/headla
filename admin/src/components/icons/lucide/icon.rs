//! Drawing a Lucide icon, and a collection's icon in its colour.

use super::chrome;
use super::loaded_icons;
use super::set::IconSet;
use dioxus::prelude::*;

/// The icon a collection shows until it gets its own.
pub const DEFAULT_ICON: &str = "folder";

/// The icon's name, or the default when it is empty (or an old emoji).
pub fn name_or_default(name: &str) -> String {
    let ok = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        name.to_string()
    } else {
        DEFAULT_ICON.to_string()
    }
}

/// The SVG shapes of an icon in the loaded set (empty while it loads).
fn shapes(set: &Option<IconSet>, name: &str) -> String {
    set.as_ref()
        .and_then(|s| {
            s.get(&name_or_default(name))
                .or_else(|| s.get(DEFAULT_ICON))
        })
        .map(|i| i.inner.clone())
        .unwrap_or_default()
}

#[component]
pub fn Lucide(name: String, #[props(default = 18)] size: u32) -> Element {
    let inner = shapes(&loaded_icons(), &name);
    rsx! {
        svg {
            class: "lucide",
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "aria-hidden": "true",
            "data-icon": "{name_or_default(&name)}",
            dangerous_inner_html: "{inner}",
        }
    }
}

/// `style` that colours an icon (and tints a tile behind it) with the collection's colour.
pub fn tint(color: &str) -> String {
    if color.is_empty() {
        String::new()
    } else {
        format!("--tint:{color};")
    }
}

/// A collection's icon in its colour.
#[component]
pub fn CollectionIcon(
    /// The collection's name (its test id).
    name: String,
    icon: String,
    color: String,
    #[props(default = 18)] size: u32,
) -> Element {
    rsx! {
        span { class: "coll-icon", style: tint(&color), "data-testid": "collection-icon-{name}",
            Lucide { name: icon, size }
        }
    }
}

/// A larger tile for page headers: the icon on a soft background of its colour.
#[component]
pub fn CollectionTile(icon: String, color: String) -> Element {
    rsx! {
        span { class: "coll-tile", style: tint(&color), "data-testid": "collection-tile",
            Lucide { name: icon, size: 22 }
        }
    }
}

/// One of the icons of the admin's own chrome (buttons, menus, the sidebar) at `size`, drawn at once
/// from the shapes in `chrome.rs`; they are the Lucide icons of the pinned set.
pub fn icon(name: &str, size: u32) -> Element {
    let inner = chrome::shapes(name).unwrap_or_default();
    rsx! {
        svg {
            width: "{size}",
            height: "{size}",
            view_box: "0 0 24 24",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "2",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            "data-icon": "{name}",
            dangerous_inner_html: "{inner}",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_fall_back_to_the_default_icon() {
        assert_eq!(name_or_default("file-text"), "file-text");
        assert_eq!(name_or_default(""), DEFAULT_ICON);
        assert_eq!(name_or_default("📄"), DEFAULT_ICON, "old emoji icons");
        assert_eq!(name_or_default("File"), DEFAULT_ICON);
    }

    #[test]
    fn a_colour_becomes_a_style() {
        assert_eq!(tint("#0E9F8E"), "--tint:#0E9F8E;");
        assert_eq!(tint(""), "");
    }
}
