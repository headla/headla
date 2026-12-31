//! The one popover of the admin: every menu, the Columns panel and every tooltip of a table use
//! it, so none of them is clipped by a card, a scrolling area or the edge of the window.
//!
//! It is drawn in a **fixed-position layer**, which no ancestor's `overflow` can clip, and placed
//! against its trigger when it opens: below it when it fits, above it when it does not, and,
//! when neither side has room, on the side with more room with a height limit so it scrolls.
//! The placement is plain arithmetic ([`place`], unit-tested); the page only measures.
//!
//! Keyboard (WAI-ARIA Authoring Practices, "Menu Button" and "Dialog (Modal)" patterns): the
//! trigger opens with Enter, Space or the arrow keys; focus moves into the popover; Escape closes
//! it and returns focus to the trigger; in a menu the arrow keys, Home and End move between the
//! items. A tooltip (WCAG 2.2 SC 1.4.13) can be dismissed with Escape, can be hovered and stays
//! until the pointer leaves both the cell and the tooltip.

use super::placement::{
    element, focus, focus_in, move_in_menu, place, rect_of, viewport, Align, Placement, Rect,
};
use crate::platform::scroll::make_room_below;
use dioxus::prelude::*;

/// Measure the popover `id` once it is on the page and work out where it goes. None until then.
fn use_placement(
    id: String,
    anchor: ReadSignal<Option<Rect>>,
    align: Align,
    above: bool,
) -> Signal<Option<Placement>> {
    let mut placed = use_signal(|| None);
    use_effect(move || {
        let Some(a) = anchor() else {
            placed.set(None);
            return;
        };
        let size =
            element(&id).map(|e| (f64::from(e.offset_width()), f64::from(e.scroll_height())));
        placed.set(size.map(|s| place(a, s, viewport(), align, above)));
    });
    placed
}

/// The inline style of a popover: hidden until it is placed (it is measured first). Every property
/// is always written, as the page keeps one that a later style leaves out.
fn style_of(p: Option<Placement>, width: Option<f64>) -> String {
    let w = width.map(|w| format!("width:{w}px;")).unwrap_or_default();
    match p {
        None => format!("{w}left:0;top:0;bottom:auto;visibility:hidden;"),
        Some(p) => {
            let max = p
                .max_height
                .map(|m| format!("max-height:{m}px;"))
                .unwrap_or_else(|| "max-height:none;".to_string());
            let edge = match p.bottom {
                Some(b) => format!("top:auto;bottom:{}px;", b.round()),
                None => format!("top:{}px;bottom:auto;", p.top.round()),
            };
            format!(
                "{w}left:{}px;{edge}visibility:visible;{max}",
                p.left.round()
            )
        }
    }
}

/// Once the popover is placed, the keyboard focus goes into it: the element `first` names, else
/// the first item of a menu or the first control. Nothing moves when `take_focus` is off (a
/// combobox keeps the focus on its field).
fn use_focus_first(
    id: String,
    placed: Signal<Option<Placement>>,
    (menu, take_focus): (bool, bool),
    first: String,
) {
    use_effect(move || {
        if placed().is_some() && take_focus {
            let any = if menu {
                "[role=menuitem]:not(:disabled)"
            } else {
                "input, button, select, textarea, [href]"
            };
            focus_in(&id, if first.is_empty() { any } else { &first }, false);
        }
    });
}

/// Arrow keys, Home and End move between the items of a menu (WAI-ARIA "Menu Button" pattern), passing over a disabled one.
fn menu_key(e: &KeyboardEvent, menu_id: &str) {
    let item = "[role=menuitem]:not(:disabled)";
    match e.key() {
        Key::ArrowDown => move_in_menu(menu_id, 1),
        Key::ArrowUp => move_in_menu(menu_id, -1),
        Key::Home => focus_in(menu_id, item, false),
        Key::End => focus_in(menu_id, item, true),
        _ => return,
    }
    e.prevent_default();
}

/// The button that opens a popover (a menu button when `menu` is set): `Enter`, `Space` and, as
/// the Menu Button pattern asks, the arrow keys open it.
#[component]
pub fn PopoverButton(
    id: String,
    open: Signal<bool>,
    label: String,
    #[props(default)] menu: bool,
    #[props(default)] class: String,
    #[props(default)] testid: String,
    #[props(default)] title: String,
    /// The keys that work the button too (`aria-keyshortcuts`, for example `Control+S Meta+S`): the tooltip shows them after the label.
    #[props(default)]
    keys: String,
    /// The button cannot be pressed (the half of a split button whose other half cannot: one state for one button, issue #341).
    #[props(default)]
    disabled: bool,
    children: Element,
) -> Element {
    let mut open = open;
    let panel = format!("{id}-popover");
    rsx! {
        button {
            id: "{id}",
            class: "{class}",
            r#type: "button",
            disabled,
            "aria-haspopup": if menu { "menu" } else { "dialog" },
            "aria-expanded": if open() { "true" } else { "false" },
            "aria-controls": "{panel}",
            "aria-label": if label.is_empty() { None } else { Some(label.clone()) },
            title: if title.is_empty() { None } else { Some(title.clone()) },
            "aria-keyshortcuts": if keys.is_empty() { None } else { Some(keys.clone()) },
            "data-testid": "{testid}",
            onclick: move |_| open.set(!open()),
            onkeydown: move |e| {
                if matches!(e.key(), Key::ArrowDown | Key::ArrowUp) {
                    e.prevent_default();
                    open.set(true);
                }
            },
            {children}
        }
    }
}

/// What a Popover is given.
#[derive(Props, Clone, PartialEq)]
pub struct PopoverProps {
    pub id: String,
    pub open: Signal<bool>,
    pub label: String,
    #[props(default)]
    pub menu: bool,
    #[props(default)]
    pub align_start: bool,
    #[props(default)]
    pub width: Option<f64>,
    /// The element the popover is placed against, when that is not the trigger (the box around a
    /// field); `id` stays the element that gets the focus back. Several ids may be given, separated
    /// by a space: the first one on the page is the one (the box of the chips, else the button).
    #[props(default)]
    pub anchor: String,
    /// As wide as the trigger (a list under a field).
    #[props(default)]
    pub match_width: bool,
    /// Focus moves into the popover when it opens (off for a combobox's list).
    #[props(default = true)]
    pub take_focus: bool,
    /// The element that gets the focus first (a CSS selector), else the first control.
    #[props(default)]
    pub first: String,
    /// The role of the popover when it is neither a menu nor a dialog (`listbox`).
    #[props(default)]
    pub role: String,
    #[props(default)]
    pub testid: String,
    /// On a phone: the room, in pixels, the page makes under the trigger before the menu opens, so the menu goes below its button and does
    /// not cover the words above it (#914). 0: the page is not moved.
    #[props(default)]
    pub room_below: f64,
    pub children: Element,
}

/// The role of the popover: the one asked for, else menu or dialog.
fn role_of(p: &PopoverProps) -> String {
    match (p.role.is_empty(), p.menu) {
        (false, _) => p.role.clone(),
        (true, true) => "menu".to_string(),
        (true, false) => "dialog".to_string(),
    }
}

/// The popover itself, for the [`PopoverButton`] with the same `id`.
#[component]
pub fn Popover(props: PopoverProps) -> Element {
    let mut open = props.open;
    let panel = format!("{}-popover", props.id);
    let anchor_ids = if props.anchor.is_empty() {
        props.id.clone()
    } else {
        props.anchor.clone()
    };
    // Measured once the page around it is drawn (the box it goes under may have just changed).
    let mut anchor = use_signal(|| None::<Rect>);
    let (room, trigger_id) = (props.room_below, props.id.clone());
    use_effect(move || {
        if open() && room > 0.0 && viewport().0 <= 600.0 {
            make_room_below(&trigger_id, room);
        }
        anchor.set(if open() {
            anchor_ids.split_whitespace().find_map(rect_of)
        } else {
            None
        });
    });
    let align = if props.align_start {
        Align::Start
    } else {
        Align::End
    };
    let placed = use_placement(panel.clone(), anchor.into(), align, false);
    use_focus_first(
        panel.clone(),
        placed,
        (props.menu, props.take_focus),
        props.first.clone(),
    );
    if !open() {
        return rsx! {};
    }
    let width = props
        .width
        .or_else(|| anchor().filter(|_| props.match_width).map(|r| r.w));
    let (trigger, menu_id, menu, role) =
        (props.id.clone(), panel.clone(), props.menu, role_of(&props));
    rsx! {
        div { class: "popover-scrim", onclick: move |_| open.set(false) }
        div {
            id: "{panel}", class: if menu { "popover popover-menu" } else { "popover" }, role: "{role}",
            "aria-label": "{props.label}", "data-testid": "{props.testid}", tabindex: "-1", style: style_of(placed(), width),
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    open.set(false);
                    focus(&trigger);
                } else if menu {
                    menu_key(&e, &menu_id);
                }
            },
            {props.children}
        }
    }
}

/// A tooltip of a table cell: above the cell when there is room, shown by the table. Centred on the cell, or with `align_start`
/// starting at its left edge (for a target at the edge of a card, so the tooltip stays over the card).
#[component]
pub fn Tooltip(
    id: String,
    text: String,
    /// A second line under `text`, in the smaller, softer type of a menu item's hint (empty: none).
    #[props(default)]
    hint: String,
    anchor: Rect,
    on_enter: EventHandler<()>,
    on_leave: EventHandler<()>,
    #[props(default)] align_start: bool,
    /// Ends at the right edge of its target (a target at the right edge of a card).
    #[props(default)]
    align_end: bool,
    /// Below the target (the tooltip of a button in a table row or header must not cover the row or the titles above it).
    #[props(default)]
    below: bool,
) -> Element {
    let rect = use_signal(move || Some(anchor));
    let align = match (align_start, align_end) {
        (true, _) => Align::Start,
        (_, true) => Align::End,
        _ => Align::Center,
    };
    let placed = use_placement(id.clone(), rect.into(), align, !below);
    rsx! {
        div {
            id: "{id}",
            class: "tooltip",
            role: "tooltip",
            "data-testid": "tooltip",
            style: style_of(placed(), None),
            onmouseenter: move |_| on_enter.call(()),
            onmouseleave: move |_| on_leave.call(()),
            "{text}"
            if !hint.is_empty() {
                span { class: "tooltip-hint", "data-testid": "tooltip-hint", "{hint}" }
            }
        }
    }
}
