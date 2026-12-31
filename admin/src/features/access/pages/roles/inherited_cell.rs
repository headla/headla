//! The parts of a cell of the Access table in which a base or an access policy has a say (issues #1367, #1369, #1471): the items of its menu
//! that open the source, and the cell of a person who may only read the role. That one is read-only; pressing it opens the place where
//! the source is managed (`source`).

use super::base::Source;
use super::cell::{cell_name, LevelFace, Place};
use super::joined::Inherited;
use super::source;
use crate::app::state::AppState;
use crate::components::{icons, MenuDivider};
use dioxus::prelude::*;

/// The items for the `sources` of a cell of the role `current`: one for each place that manages some of them, so two policies attached to one role
/// are one item.
fn places(sources: Vec<Source>, current: &str) -> Vec<(Source, source::Managed)> {
    let mut found: Vec<(Source, source::Managed)> = vec![];
    for from in sources {
        let place = source::place_of(&from, current);
        if !found.iter().any(|(_, known)| *known == place) {
            found.push((from, place));
        }
    }
    found
}

/// The end of the menu of a cell in which `sources` have a say: the items that close the menu and open the places where they are managed.
#[component]
pub fn OpenSources(
    id: String,
    sources: Vec<Source>,
    current: String,
    open: Signal<bool>,
) -> Element {
    let st = use_context::<AppState>();
    let tab = try_use_context::<super::open_tab::TabHandle>();
    let mut open = open;
    rsx! {
        MenuDivider {}
        for (from, place) in places(sources, &current) {
            button {
                key: "{from.id}", class: "menu-item menu-item-row menu-item-long", r#type: "button", role: "menuitem", tabindex: "-1",
                "data-testid": "{id}-open-{from.id}",
                onclick: move |_| {
                    open.set(false);
                    source::open(st, tab, &place);
                },
                span { class: "menu-item-icon", {icons::icon("arrow-right", 14)} }
                span { {source::offer(&from)} }
            }
        }
    }
}

/// The cell of `place` as `from` says it, for a person who may only read the role. `title` is the row's name for the screen reader.
#[component]
pub fn InheritedCell(place: Place, title: String, from: Inherited) -> Element {
    let st = use_context::<AppState>();
    let tab = try_use_context::<super::open_tab::TabHandle>();
    let Place {
        resource,
        privilege,
        role,
    } = place;
    let Some(nearest) = from.sources.first() else {
        return rsx! {};
    };
    let to = source::place_of(nearest, &role);
    let id = format!("level-{resource}-{privilege}");
    let note = source::note(&from);
    // The name holds the words the button shows (WCAG 2.5.3); the tooltip adds why, and where it leads.
    let name = cell_name(privilege, &title, from.level, &note);
    let tip = source::tip(&name, &from, &source::opens(nearest));
    let shade = format!("level-{}", from.level.key());
    let look = ["level-btn", &shade, "level-inherited"].join(" ");
    rsx! {
        div { class: "level-cell", "data-testid": "{id}", "data-level": from.level.key(), "data-inherited": from.ids(),
            button {
                class: look, r#type: "button", title: tip, "aria-label": name, "data-testid": "inherited-{resource}-{privilege}",
                onclick: move |_| source::open(st, tab, &to),
                LevelFace { level: from.level, note, id: id.clone() }
            }
        }
    }
}
