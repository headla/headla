//! The heading menu (issue #513): a right-click on a column heading, or the context-menu key or Shift+F10 on a focused one, opens the
//! column's own menu where the pointer is (or under the heading, for the keyboard): sort, hide, pin, move, width and filter by the
//! column. The lines are made by [`items`] (pure, unit-tested) and drawn once for both ways of opening it.

use super::columns::ColumnLayout;
use super::pins::width_now;
use super::resize::{fit, header_id, nudge, MENU_STEP};
use super::sort::Sort;
use super::table_state::Table;
use super::types::Column;
use crate::components::{icons, MenuDivider, MenuLabel, Popover};
use crate::i18n::{isolate, t};
use crate::platform::measure::rect_of;
use dioxus::prelude::*;

/// The heading the menu was asked on and the point it opens at, in window coordinates.
#[derive(Clone, PartialEq, Debug)]
pub struct HeadAt {
    pub key: String,
    pub x: f64,
    pub y: f64,
    /// The menu ends at the point (a menu button at a heading's end), instead of starting at it (a right-click).
    pub end: bool,
    /// The id of the element that opened the menu: the focus returns to it when the menu closes (a heading itself takes no focus).
    pub back: String,
}

/// One kind of line of the menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Id {
    SortAsc,
    SortDesc,
    Hide,
    Pin,
    Left,
    Right,
    Narrower,
    Wider,
    ResetWidth,
    Filter,
}

impl Id {
    fn name(self) -> &'static str {
        match self {
            Id::SortAsc => "sort-asc",
            Id::SortDesc => "sort-desc",
            Id::Hide => "hide",
            Id::Pin => "pin",
            Id::Left => "left",
            Id::Right => "right",
            Id::Narrower => "narrower",
            Id::Wider => "wider",
            Id::ResetWidth => "reset-width",
            Id::Filter => "filter",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Id::SortAsc => "arrow-up",
            Id::SortDesc => "arrow-down",
            Id::Hide => "eye-off",
            Id::Pin => "pin",
            Id::Left => "chevron-left",
            Id::Right => "chevron-right",
            Id::Narrower => "minus",
            Id::Wider => "plus",
            Id::ResetWidth => "undo-2",
            Id::Filter => "funnel",
        }
    }

    fn label(self, pinned: bool) -> String {
        match self {
            Id::SortAsc => t!("components-data-table-head-sort-asc"),
            Id::SortDesc => t!("components-data-table-head-sort-desc"),
            Id::Hide => t!("components-data-table-head-hide"),
            Id::Pin if pinned => t!("components-data-table-head-unpin"),
            Id::Pin => t!("components-data-table-head-pin"),
            Id::Left => t!("components-data-table-head-left"),
            Id::Right => t!("components-data-table-head-right"),
            Id::Narrower => t!("components-data-table-head-narrower"),
            Id::Wider => t!("components-data-table-head-wider"),
            Id::ResetWidth => t!("components-data-table-head-reset-width"),
            Id::Filter => t!("components-data-table-head-filter"),
        }
    }
}

/// A line of the menu: what it does, whether it can be used now, and whether it is the state the column is in (the sorted direction, pinned).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Item {
    pub id: Id,
    pub disabled: bool,
    pub on: bool,
}

/// Do these keys ask for the menu of the focused heading: the context-menu key, or Shift+F10 (F10 alone is the browser's).
pub(super) fn opens_menu(key: &Key, shift: bool) -> bool {
    *key == Key::ContextMenu || (shift && *key == Key::F10)
}

/// The lines for the column `key`: sort only when the column sorts, filter only when the page can filter by it. A move counts only the shown
/// columns, as the Columns menu's buttons do, and the last shown column cannot be hidden.
pub(super) fn items(
    layout: &ColumnLayout,
    key: &str,
    sort: &Sort,
    sortable: bool,
    filterable: bool,
) -> Vec<Item> {
    let shown: Vec<&str> = layout
        .columns
        .iter()
        .filter(|c| c.visible)
        .map(|c| c.key.as_str())
        .collect();
    let Some(at) = shown.iter().position(|k| *k == key) else {
        return vec![];
    };
    let at = Some(at);
    let pinned = layout.columns.iter().any(|c| c.key == key && c.pinned);
    let line = |id, disabled, on| Item { id, disabled, on };
    let direction = |desc| matches!(sort, Some((k, d)) if k == key && *d == desc);
    let mut out = vec![];
    if sortable {
        out.push(line(Id::SortAsc, false, direction(false)));
        out.push(line(Id::SortDesc, false, direction(true)));
    }
    out.push(line(Id::Hide, shown.len() <= 1, false));
    out.push(line(Id::Pin, false, pinned));
    out.push(line(Id::Left, at.is_none_or(|n| n == 0), false));
    out.push(line(
        Id::Right,
        at.is_none_or(|n| n + 1 >= shown.len()),
        false,
    ));
    out.push(line(Id::Narrower, false, false));
    out.push(line(Id::Wider, false, false));
    // A pinned column fits its content; any other has a width to forget only when somebody set it (or a pin left it).
    let sized = layout
        .columns
        .iter()
        .any(|c| c.key == key && c.width.is_some());
    out.push(line(Id::ResetWidth, !pinned && !sized, false));
    if filterable {
        out.push(line(Id::Filter, false, false));
    }
    out
}

/// Ask for the menu of a heading at a point (the pointer, or a corner of the heading).
pub(super) fn open_at(table: Table, key: &str, x: f64, y: f64, back: &str) {
    open_with(table, key, (x, y), false, back);
}

fn open_with(table: Table, key: &str, (x, y): (f64, f64), end: bool, back: &str) {
    let (mut at, mut open) = (table.head_at, table.head_open);
    at.set(Some(HeadAt {
        key: key.into(),
        x,
        y,
        end,
        back: back.into(),
    }));
    open.set(true);
}

/// Ask for the menu of the focused heading `key` (its cell is `header`), under its left edge (the keyboard has no pointer); the focus
/// returns to the button `back` that was focused.
pub(super) fn open_under(table: Table, key: &str, header: &str, back: &str) {
    if let Some(r) = rect_of(header) {
        open_at(table, key, r.x, r.y + r.h, back);
    }
}

/// Ask for the menu of the heading `key` from the menu button `button` (a heading's, or a line of the Columns menu): under the button, its
/// right edge on the button's, so the menu stays over the card.
pub(super) fn open_from(table: Table, key: &str, button: &str) {
    if let Some(r) = rect_of(button) {
        open_with(table, key, (r.x + r.w, r.y + r.h), true, button);
    }
}

/// A change of the layout for a column, given its key and the width it has on the page (a pin keeps that width).
type LayoutChange = fn(&mut ColumnLayout, &str, Option<u32>);

/// What a line does to the layout of the columns, when it is a change of the layout (the others sort, or filter, or move an edge).
pub(super) fn layout_change(id: Id) -> Option<LayoutChange> {
    match id {
        Id::Hide => Some(|l, k, _| l.toggle_visible(k)),
        Id::Pin => Some(|l, k, now| l.toggle_pin(k, now)),
        Id::ResetWidth => Some(|l, k, _| l.auto_width(k)),
        Id::Left => Some(|l, k, _| l.move_by(k, -1)),
        Id::Right => Some(|l, k, _| l.move_by(k, 1)),
        _ => None,
    }
}

/// The step of a width line, in pixels: negative for narrower, none for the other lines.
pub(super) fn width_step(id: Id) -> Option<i32> {
    match id {
        Id::Narrower => Some(-MENU_STEP),
        Id::Wider => Some(MENU_STEP),
        _ => None,
    }
}

fn is_pinned(table: Table, key: &str) -> bool {
    let layout = table.layout.peek();
    layout.columns.iter().any(|c| c.key == key && c.pinned)
}

fn do_line(
    table: Table,
    columns: &[Column],
    key: &str,
    id: Id,
    on_filter: Option<EventHandler<String>>,
) {
    // A pinned column keeps a fixed width, so its reset is the width its content needs, as Enter on its edge.
    if id == Id::ResetWidth && is_pinned(table, key) {
        // A phone's card draws no heading to measure: forget the width, it is kept once a heading shows (issue #1321).
        if width_now(table, key).is_none() {
            return table.change(columns, |l| l.forget_width(key));
        }
        return fit(table, columns, key);
    }
    if let Some(change) = layout_change(id) {
        return table.change(columns, |l| change(l, key, width_now(table, key)));
    }
    if let Some(step) = width_step(id) {
        return nudge(table, columns, key, step);
    }
    match id {
        Id::SortAsc => table.sort_to(key, false),
        Id::SortDesc => table.sort_to(key, true),
        _ => {
            if let Some(f) = on_filter.filter(|_| id == Id::Filter) {
                f.call(key.to_string());
            }
        }
    }
}

/// The menu itself: one component for both ways of opening it. Nothing is drawn until a heading asked for it.
#[component]
pub fn HeadMenu(
    table: Table,
    columns: Vec<Column>,
    on_filter: Option<EventHandler<String>>,
) -> Element {
    let Some(at) = table.head_at.read().clone() else {
        return rsx! {};
    };
    let Some(def) = columns.iter().find(|c| c.key == at.key).cloned() else {
        return rsx! {};
    };
    let layout = table.layout.read().clone().reconcile(&columns);
    let sorted = table.sort.read().clone();
    let can_filter = def.filterable && on_filter.is_some();
    let lines = items(&layout, &at.key, &sorted, def.sortable, can_filter);
    let (point, mut open) = (
        format!("{}-point", header_id(&table.list.read(), &at.key)),
        table.head_open,
    );
    let pinned = layout.columns.iter().any(|c| c.key == at.key && c.pinned);
    // Keyed by the heading: the popover reads its ids once, so a menu for another heading must mount again.
    rsx! { Fragment { key: "{at.key}",
        // A point where the pointer was: the menu is placed against it.
        div { id: "{point}", class: "head-menu-point", "aria-hidden": "true", style: "left:{at.x}px;top:{at.y}px" }
        Popover {
            id: at.back.clone(), anchor: point.clone(), open: table.head_open, menu: true, align_start: !at.end,
            label: t!("components-data-table-head-menu", label = isolate(&def.label)), testid: "head-menu",
            MenuLabel { text: def.label.clone(), testid: "head-menu-title" }
            MenuDivider {}
            for item in lines {
                button {
                    key: "{item.id.name()}", class: "menu-item menu-item-row", r#type: "button", role: "menuitem", tabindex: "-1",
                    disabled: item.disabled, "data-testid": "head-{item.id.name()}", "aria-current": if item.on { Some("true") } else { None },
                    onclick: {
                        let (cols, key) = (columns.clone(), at.key.clone());
                        move |_| {
                            do_line(table, &cols, &key, item.id, on_filter);
                            open.set(false);
                        }
                    },
                    span { class: "menu-item-icon", {icons::icon(item.id.icon(), 16)} }
                    {item.id.label(pinned)}
                    if item.on { span { class: "menu-item-check", {icons::icon("check", 14)} } }
                }
            }
        }
    } }
}

#[cfg(test)]
#[path = "head_menu_tests.rs"]
mod tests;
