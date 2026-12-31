//! One cell of the Access table: a menu button that says No, All, Some or Blocked. No, All and Blocked are set at once; Some opens
//! the side panel, where the three plain questions are answered. A cell in which a base or an access policy of the role
//! has a say shows what counts and where it comes from; its menu sets the role's own level and opens the source (issues #1367, #1369, #1471).

use super::actions;
use super::inherited_cell::{InheritedCell, OpenSources};
use super::joined::Inherited;
use super::level::{
    action_label, choices, draft_of, level_label, level_of, no_longer_applies, shown, CellDraft,
    Level,
};
use super::source;
use super::turns::CellKey;
use super::words;
use crate::app::state::AppState;
use crate::components::{icons, MenuLabel, Popover, PopoverButton};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_wire::access::{Grant, Policy};

/// The icon of a level.
fn icon_of(level: Level) -> Element {
    match level {
        Level::No => icons::icon("minus", 14),
        Level::All => icons::icon("list", 14),
        Level::Some => icons::icon("sliders-horizontal", 14),
        Level::Blocked => icons::icon("ban", 14),
    }
}

/// The words of a level, and after a dot a few words of how far it goes (Some) or why it changes nothing (an old public deny). A note with
/// a second part (a limit and what is filled in, issue #1311) puts that part on a line of its own, so no word is cut off in the cell.
#[component]
pub(super) fn LevelFace(level: Level, note: String, id: String) -> Element {
    let (note, more) = match note.split_once(" · ") {
        Some((first, rest)) => (first.to_string(), rest.to_string()),
        None => (note, String::new()),
    };
    rsx! {
        span { class: if more.is_empty() { "level-text" } else { "level-text level-stack" },
            span { class: "level-main",
                span { class: "level-line", {icon_of(level)} span { {level_label(level)} } }
                if !note.is_empty() {
                    // The dot is a piece of its own, so the gap before it and after it are the same.
                    span { class: "level-dot", "aria-hidden": "true", "·" }
                    span { class: "level-note", "data-testid": "{id}-note", "{note}" }
                }
            }
            if !more.is_empty() { span { class: "level-note level-more", "data-testid": "{id}-more", "{more}" } }
        }
    }
}

/// What a row and an action are: the place of a cell.
#[derive(Clone, PartialEq)]
pub struct Place {
    pub resource: String,
    pub privilege: &'static str,
    pub role: String,
}

/// Set the level `choice` on the cell `at`: No, All and Blocked are set at once, Some opens the side panel with the cell's limits.
fn choose(
    st: AppState,
    at: &Place,
    choice: Level,
    (grants, policies): (&[Grant], &[Policy]),
    mut panel: Signal<Option<CellDraft>>,
) {
    let cell = CellKey {
        role: at.role.clone(),
        collection: at.resource.clone(),
        privilege: at.privilege.to_string(),
    };
    match choice {
        Level::No => actions::choose_no(st, cell),
        Level::All => actions::choose_all(st, cell),
        Level::Blocked => actions::choose_blocked(st, cell),
        Level::Some => {
            let (role, coll) = (&at.role, &at.resource);
            panel.set(Some(draft_of(grants, policies, role, coll, at.privilege)));
        }
    }
}

/// The menu of a cell: the levels a person may choose. No, All and Blocked are set at once; Some opens the side panel. `level` is the
/// role's own. A cell in which bases or access policies have a say (`from`) says that the levels are the role's own, and leads to each of them.
#[component]
fn LevelMenu(
    place: Place,
    level: Level,
    limits: bool,
    open: Signal<bool>,
    grants: Vec<Grant>,
    policies: Vec<Policy>,
    panel: Signal<Option<CellDraft>>,
    from: Option<Inherited>,
) -> Element {
    let st = use_context::<AppState>();
    let (mut open, at) = (open, place);
    let id = format!("level-{}-{}", at.resource, at.privilege);
    let sources = from.map(|f| f.sources).unwrap_or_default();
    // The way to a source needs more room than the cell is wide (a phone cell is about 138 px), and more under it.
    let (room, width) = if sources.is_empty() {
        (190.0, None)
    } else {
        (320.0, Some(220.0))
    };
    rsx! {
        Popover { id: id.clone(), open, menu: true, align_start: true, match_width: true, width, room_below: room, label: action_label(at.privilege), testid: "{id}-list",
            if !sources.is_empty() { MenuLabel { text: t!("access-cell-own-level"), testid: "{id}-own" } }
            for choice in choices(limits, &at.role) {
                button {
                    key: "{choice.key()}",
                    class: "menu-item menu-item-row",
                    r#type: "button",
                    role: "menuitem",
                    tabindex: "-1",
                    "aria-current": if choice == level { "true" } else { "false" },
                    "data-testid": "{id}-{choice.key()}",
                    onclick: {
                        let (at, grants, policies) = (at.clone(), grants.clone(), policies.clone());
                        move |_| {
                            open.set(false);
                            choose(st, &at, choice, (&grants, &policies), panel);
                        }
                    },
                    span { class: "menu-item-icon", {icon_of(choice)} }
                    span { {level_label(choice)} }
                    if choice == level { span { class: "menu-item-check", {icons::icon("check", 16)} } }
                }
            }
            if !sources.is_empty() { OpenSources { id, sources, current: at.role.clone(), open } }
        }
    }
}

/// The name of a cell for a screen reader and its tooltip: the action, the row and the level with, for Some, `note`.
pub(super) fn cell_name(privilege: &'static str, title: &str, level: Level, note: &str) -> String {
    let said = if note.is_empty() {
        level_label(level)
    } else {
        format!("{} · {note}", level_label(level))
    };
    t!(
        "access-cell-label",
        action = action_label(privilege),
        resource = isolate(title),
        level = said
    )
}

/// The test of the permission grid reads the effect: an allow is All or Some, a deny is Blocked, nothing is "".
fn effect_of(level: Level) -> &'static str {
    match level {
        Level::All | Level::Some => "allow",
        Level::Blocked => "deny",
        Level::No => "",
    }
}

/// Some says how far it goes in a few words under it, so the colour is not all there is to read: (the few words, all of it). An old public
/// deny is shown as No with "Not applied"; the tooltip says that blocking the public role has no effect.
fn notes(level: Level, (grants, policies): (&[Grant], &[Policy]), at: &Place) -> (String, String) {
    if level == Level::Some {
        let draft = draft_of(grants, policies, &at.role, &at.resource, at.privilege);
        (words::short_note(&draft), words::note(&draft))
    } else if no_longer_applies(level, &at.role) {
        (
            t!("access-cell-deny-void-short"),
            t!("access-cell-deny-void"),
        )
    } else {
        (String::new(), String::new())
    }
}

/// What a cell shows: the level that counts, the role's own one, the note under or beside it, its name, its tooltip and its classes.
struct Face {
    level: Level,
    own: Level,
    note: String,
    name: String,
    tip: String,
    look: String,
}

/// The face of the cell `at`, in the row called `title`; `from`: what the bases and access policies have to say in it.
fn face_of(at: &Place, title: &str, held: (&[Grant], &[Policy]), from: Option<&Inherited>) -> Face {
    let set = level_of(held.0, held.1, &at.role, &at.resource, at.privilege);
    let own = shown(set, &at.role);
    let level = from.map_or(own, |f| f.level);
    let (note, whole) = match from {
        Some(from) => (source::note(from), source::note(from)),
        None => notes(set, held, at),
    };
    let shade = format!("level-{}", if own == set { level.key() } else { "void" });
    let inherited = from.map_or("", |_| "level-inherited");
    let tip = cell_name(at.privilege, title, level, &whole);
    Face {
        level,
        own,
        // The name of the button holds the same words as the text it shows (WCAG 2.5.3, label in name), so the note is part of it; the
        // tooltip says all of it, and why the sources decide the cell.
        name: cell_name(at.privilege, title, level, &note),
        tip: from.map_or(tip.clone(), |f| source::tip(&tip, f, "")),
        note,
        look: ["level-btn", &shade, inherited].join(" "),
    }
}

/// The cell for one privilege of one row. `title` is the row's name for the screen reader. `locked`: the person may only read roles,
/// so the cell says its level and changes nothing (issue #546). `from`: a base or an access policy has a say in the cell.
#[component]
pub fn LevelCell(
    place: Place,
    title: String,
    limits: bool,
    locked: bool,
    grants: Vec<Grant>,
    policies: Vec<Policy>,
    #[props(!optional)] from: Option<Inherited>,
    panel: Signal<Option<CellDraft>>,
) -> Element {
    let open = use_signal(|| false);
    if let Some(from) = from.clone().filter(|_| locked) {
        return rsx! { InheritedCell { place, title, from } };
    }
    let Face {
        level,
        own,
        note,
        name,
        tip,
        look,
    } = face_of(&place, &title, (&grants, &policies), from.as_ref());
    let spot = format!("{}-{}", place.resource, place.privilege);
    let id = format!("level-{spot}");
    let marked = from.as_ref().map(Inherited::ids);
    rsx! {
        div { class: "level-cell", "data-testid": "{id}", "data-level": level.key(), "data-effect": effect_of(level),
            "data-inherited": marked,
            if locked {
                span { class: [look.as_str(), "level-static"].join(" "), title: tip, "aria-label": name, role: "img", LevelFace { level, note, id: id.clone() } }
            } else {
                PopoverButton { id: id.clone(), open, menu: true, label: name, title: tip, testid: "grant-{spot}", class: look,
                    LevelFace { level, note, id: id.clone() }
                }
                LevelMenu { place, level: own, limits, open, grants, policies, panel, from }
            }
        }
    }
}

#[cfg(test)]
#[path = "cell_source_tests.rs"]
mod source_tests;
#[cfg(test)]
#[path = "cell_tests.rs"]
mod tests;
