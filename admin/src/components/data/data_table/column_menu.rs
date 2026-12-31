//! The "Columns" menu: show or hide, pin, reorder and resize columns, and the row density. The buttons of a column come in groups
//! joined like one control (pin; up and down; narrower and wider), each group named over the list; on a phone the menu is a sheet
//! along the bottom edge, with a title and a close button (issue #248 review), and lists only the columns a phone draws (issue #380).

use super::head_menu::open_from;
use super::menu_entries::{entries, mover, Entry};
use super::pins::width_now;
use super::resize::{nudge, MENU_STEP};
use super::table_state::Table;
use super::types::{Column, Density};
use crate::components::{icons, Checkbox, Opt, Popover, PopoverButton, SegmentedControl};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// A small icon button of the menu: an outlined button of the admin, with its disabled look. It has no `title`: the native tooltip opens
/// over the row below and hides its buttons (issue #489); the group's heading and the button's `aria-label` name it.
#[component]
fn Mini(
    label: String,
    testid: String,
    #[props(default)] on: Option<bool>,
    #[props(default)] disabled: bool,
    #[props(default)] id: String,
    onclick: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        button {
            id: if id.is_empty() { None } else { Some(id.clone()) },
            class: if on == Some(true) { "btn btn-default dt-mini on" } else { "btn btn-default dt-mini" },
            r#type: "button",
            "aria-pressed": on.map(|b| b.to_string()),
            "aria-label": "{label}",
            disabled,
            "data-testid": "{testid}",
            onclick: move |_| onclick.call(()),
            {children}
        }
    }
}

/// Below this width the window is a phone: the columns that are not on a phone are not drawn (the style sheet's 600 px).
pub(super) const PHONE: u32 = 600;

#[component]
fn ColumnItem(
    table: Table,
    def: Column,
    columns: Vec<Column>,
    entry: Entry,
    phone: bool,
) -> Element {
    let (key, name) = (def.key.clone(), def.label.clone());
    let (first, last, visible) = (
        entry.before.is_none(),
        entry.after.is_none(),
        entry.state.visible,
    );
    let up = mover(phone, key.clone(), -1, entry.before.clone());
    let down = mover(phone, key.clone(), 1, entry.after.clone());
    let (k1, k2, k5, k6) = (key.clone(), key.clone(), key.clone(), key);
    let (c1, c2, c3, c4) = (
        columns.clone(),
        columns.clone(),
        columns.clone(),
        columns.clone(),
    );
    let (c5, c6) = (columns.clone(), columns);
    // The heading's own menu (issue #513) from the Columns menu too: a phone shows no headings, so this is its way to it.
    let menu_id = format!("col-menu-{}-{}", table.list.read(), def.key);
    let (menu_key, button) = (def.key.clone(), menu_id.clone());
    rsx! {
        li { class: "dt-menu-item",
            Checkbox {
                label: def.label.clone(),
                checked: visible,
                testid: "col-toggle-{def.key}",
                onchange: move |_| table.change(&c1, |l| l.toggle_visible(&k1)),
            }
            span { class: "grow" }
            span { class: "dt-group dt-group-pin",
                Mini { label: t!("components-data-table-pin", label = isolate(&def.label)), testid: "col-pin-{def.key}", on: entry.state.pinned,
                    onclick: move |_| table.change(&c2, |l| l.toggle_pin(&k2, width_now(table, &k2))), {icons::icon("pin", 14)} }
            }
            span { class: "dt-group dt-group-order",
                Mini { label: t!("components-data-table-move-up", label = isolate(&name)), testid: "col-left-{def.key}", disabled: first,
                    onclick: move |_| table.change(&c3, &up), {icons::icon("chevron-up", 14)} }
                Mini { label: t!("components-data-table-move-down", label = isolate(&name)), testid: "col-right-{def.key}", disabled: last,
                    onclick: move |_| table.change(&c4, &down), {icons::icon("chevron-down", 14)} }
            }
            // A hidden column has no edge to move: its width buttons wait until it shows (issue #248).
            span { class: "dt-group dt-group-width",
                Mini { label: t!("components-data-table-narrower", label = isolate(&def.label)), testid: "col-narrower-{def.key}", disabled: !visible,
                    onclick: move |_| nudge(table, &c5, &k5, -MENU_STEP), {icons::icon("minus", 14)} }
                Mini { label: t!("components-data-table-wider", label = isolate(&def.label)), testid: "col-wider-{def.key}", disabled: !visible,
                    onclick: move |_| nudge(table, &c6, &k6, MENU_STEP), {icons::icon("plus", 14)} }
            }
            span { class: "dt-group dt-group-menu",
                Mini { label: t!("components-data-table-head-menu", label = isolate(&name)), testid: "col-menu-{def.key}", id: menu_id, disabled: !visible,
                    onclick: move |_| open_from(table, &menu_key, &button), {icons::icon("ellipsis", 14)} }
            }
        }
    }
}

/// The top of the menu: on a phone a grip and a close button around the title, which is the sheet's; then the names of the groups of
/// buttons, over the buttons (screen readers get each button's own name, so the row of names is hidden from them).
#[component]
fn MenuHead(table: Table) -> Element {
    let mut open = table.menu_open;
    rsx! {
        div { class: "dt-menu-head",
            span { class: "dt-sheet-grip", "aria-hidden": "true" }
            div { class: "dt-menu-title", "data-testid": "columns-title", {t!("components-data-table-columns")} }
            button { class: "btn btn-subtle icon-btn dt-sheet-close", r#type: "button", "aria-label": t!("common-close"),
                "data-testid": "columns-close", onclick: move |_| open.set(false), {icons::icon("x", 18)} }
        }
        div { class: "dt-menu-heads", "aria-hidden": "true", "data-testid": "columns-heads",
            span { class: "grow" }
            span { class: "dt-group-pin", {t!("components-data-table-heading-pin")} }
            span { class: "dt-group-order", {t!("components-data-table-heading-order")} }
            span { class: "dt-group-width", {t!("components-data-table-heading-width")} }
            span { class: "dt-group-menu" }
        }
    }
}

#[component]
fn DensityPicker(table: Table) -> Element {
    let mut density = table.density;
    let options: Vec<Opt> = Density::ALL
        .iter()
        .map(|d| Opt::new(d.name(), d.label()))
        .collect();
    rsx! {
        div { class: "dt-menu-title", {t!("components-data-table-row-height")} }
        SegmentedControl {
            label: t!("components-data-table-row-height"),
            options,
            value: density().name(),
            testid: "density",
            onchange: move |name: String| {
                if let Some(d) = Density::ALL.iter().copied().find(|d| d.name() == name) {
                    density.set(d);
                }
            },
        }
    }
}

#[component]
pub fn ColumnMenu(table: Table, columns: Vec<Column>) -> Element {
    let mut open = table.menu_open;
    let layout = table.layout.read().clone().reconcile(&columns);
    let reset = columns.clone();
    let id = format!("columns-{}", table.list.read());
    let phone = crate::platform::media::window_width() <= PHONE;
    rsx! {
        PopoverButton {
            id: id.clone(), open: table.menu_open, label: t!("components-data-table-columns"), testid: "columns-menu",
            class: "btn btn-default btn-sm",
            {icons::icon("sliders-horizontal", 16)}
            span { class: "btn-label", {t!("components-data-table-columns")} }
        }
        // The panel is drawn in the popover layer, so the table card cannot cut it off.
        Popover { id, open: table.menu_open, label: t!("components-data-table-columns"), width: 420.0, testid: "columns-popover",
            MenuHead { table }
            ul { class: "dt-menu-list", "data-testid": "columns-list",
                for entry in entries(&layout, &columns, phone) {
                    if let Some(def) = columns.iter().find(|c| c.key == entry.state.key) {
                        ColumnItem { key: "{entry.state.key}", table, def: def.clone(), columns: columns.clone(), entry: entry.clone(), phone }
                    }
                }
            }
            div { class: "dt-density", DensityPicker { table } }
            div { class: "row end dt-menu-foot",
                // The buttons of the admin's one height; Done is the main action, solid (issue #341).
                button { class: "btn btn-default", r#type: "button", "data-testid": "columns-reset",
                    onclick: move |_| table.reset(&reset), {t!("common-reset")} }
                button { class: "btn btn-filled", r#type: "button", "data-testid": "columns-done", onclick: move |_| open.set(false), {t!("common-done")} }
            }
        }
    }
}
