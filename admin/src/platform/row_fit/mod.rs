//! A table's scroll area ends on a whole row (issue #947). Where a list is taller than its room, the scroll box (`.dt-scroll`) is given a
//! `max-height` of its header plus a whole number of rows, so the last row that shows is never cut by the footer line. The box is measured
//! with no limit of its own (the room the page gives it), so a taller window shows one more row at once. It is measured again when the
//! window, the page around the card or the rows change, one frame after the change, never inside the observer's own callback.

mod sizes;

use super::dom::element;
use sizes::{card_floor, fitted_height, floor_for};
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// A watch on a card's scroll box; it stops when dropped.
pub struct RowFitWatch {
    resize: web_sys::ResizeObserver,
    parts: web_sys::MutationObserver,
    window: web_sys::Window,
    card: Option<web_sys::HtmlElement>,
    scroll: web_sys::HtmlElement,
    /// The animation frame asked for and not yet drawn (0: none).
    frame_id: Rc<Cell<i32>>,
    _on_change: Closure<dyn FnMut()>,
    _on_parts: Closure<dyn FnMut()>,
    _frame: Closure<dyn FnMut()>,
}

impl Drop for RowFitWatch {
    fn drop(&mut self) {
        self.resize.disconnect();
        self.parts.disconnect();
        // A frame that is asked for must not call the closure that goes with the watch (issue #1416).
        let id = self.frame_id.replace(0);
        if id != 0 {
            let _ = self.window.cancel_animation_frame(id);
        }
        // The card's own floor goes with the watch: a list that loads or has no rows stands as low as its content.
        if let Some(card) = self.card.as_ref() {
            let _ = card.style().remove_property("min-height");
        }
        let _ = self.scroll.style().remove_property("min-height");
        let _ = self.window.remove_event_listener_with_callback(
            "resize",
            self._on_change.as_ref().unchecked_ref(),
        );
    }
}

/// Where the page (`.main`) of the card with the id `card_id` is scrolled to. Call the result after the card's watch was made again: dropping a
/// watch takes its floors away, which can clamp the page's position before the new watch has set them (issue #1416).
pub fn keep_page(card_id: &str) -> impl FnOnce() {
    let page = element(card_id)
        .and_then(|e| e.closest(".main").ok().flatten())
        .map(|main| (main.scroll_top(), main));
    move || {
        if let Some((top, main)) = page {
            main.set_scroll_top(top);
        }
    }
}

/// The page-filling card around a scroll box, if it has one.
fn fill_card(scroll: &web_sys::HtmlElement) -> Option<web_sys::HtmlElement> {
    scroll.closest(".dt-fill").ok().flatten()?.dyn_into().ok()
}

/// Watch every part of the card for size: its toolbar and footer change height with the filters and the selection (issue #1416). Observing a
/// part again is harmless, so this is also called when a part is added.
fn observe_parts(resize: &web_sys::ResizeObserver, card: &web_sys::Element) {
    let parts = card.children();
    for i in 0..parts.length() {
        resize.observe(&parts.item(i).unwrap_or_else(|| card.clone()));
    }
}

/// A card that clips its content keeps room for its heading and three rows: [`floor_of`] gives the scroll box that smallest height, and a card
/// the page squeezed below its content is made as tall as the content. Dropping the floor to measure shrinks the page's scroll range, which
/// can clamp the page's position: it is put back (issue #1416).
fn keep_room(card: &web_sys::HtmlElement) {
    let page = card
        .closest(".main")
        .ok()
        .flatten()
        .map(|m| (m.scroll_top(), m));
    let style = card.style();
    let _ = style.remove_property("min-height");
    let (now, content, shown) = (
        f64::from(card.offset_height()),
        f64::from(card.scroll_height()),
        f64::from(card.client_height()),
    );
    if let Some(floor) = card_floor(now, content, shown) {
        let _ = style.set_property("min-height", &format!("{floor}px"));
    }
    if let Some((top, main)) = page {
        main.set_scroll_top(top);
    }
}

/// Put the one floor ([`floor_for`], from the heights the browser gives) on the scroll box of a page-filling list; none where there is no heading.
fn floor_of(scroll: &web_sys::HtmlElement) {
    let style = scroll.style();
    let _ = style.remove_property("min-height");
    let head = head_height(scroll);
    let rows: Vec<f64> = body_rows(scroll).into_iter().take(3).collect();
    // A list with no rows keeps its message in view as a row of its own (issue #1416).
    let message = scroll
        .query_selector(".empty")
        .ok()
        .flatten()
        .map(|e| e.get_bounding_client_rect().height());
    let bar = f64::from(scroll.offset_height() - scroll.client_height());
    if let Some(floor) = floor_for(head, &rows, message, bar) {
        let _ = style.set_property("min-height", &format!("{floor}px"));
    }
}

/// The height of the heading of the box (0 when it has none).
fn head_height(scroll: &web_sys::HtmlElement) -> f64 {
    scroll
        .query_selector(".dt-head")
        .ok()
        .flatten()
        .map_or(0.0, |e| e.get_bounding_client_rect().height())
}

/// The heights of the rows of the box as drawn, in order.
fn body_rows(scroll: &web_sys::HtmlElement) -> Vec<f64> {
    let mut rows = vec![];
    if let Ok(found) = scroll.query_selector_all(".dt-body-row") {
        for i in 0..found.length() {
            rows.extend(
                found
                    .item(i)
                    .and_then(|n| n.dyn_into::<web_sys::Element>().ok())
                    .map(|e| e.get_bounding_client_rect().height()),
            );
        }
    }
    rows
}

/// Set the box's `max-height` to a header plus whole rows, or leave it free when all its rows show.
fn fit(scroll: &web_sys::HtmlElement) {
    let style = scroll.style();
    let _ = style.remove_property("max-height");
    if let Some(card) = fill_card(scroll) {
        floor_of(scroll);
        keep_room(&card);
    }
    if scroll.scroll_height() <= scroll.client_height() + 1 {
        return;
    }
    let head = head_height(scroll);
    let rows = body_rows(scroll);
    // A scrollbar across the bottom takes room that is not the rows'.
    let bar = f64::from(scroll.offset_height() - scroll.client_height());
    let high = fitted_height(f64::from(scroll.client_height()), head, &rows) + bar;
    let _ = style.set_property("max-height", &format!("{high}px"));
}

/// A resize observer on everything that sets the room of the box: the box, its grid, the card's parts and the card's parent.
fn observe_room(
    on_change: &Closure<dyn FnMut()>,
    card: &web_sys::Element,
    scroll: &web_sys::Element,
    grid: &web_sys::Element,
) -> Option<web_sys::ResizeObserver> {
    let resize = web_sys::ResizeObserver::new(on_change.as_ref().unchecked_ref()).ok()?;
    resize.observe(scroll);
    resize.observe(grid);
    observe_parts(&resize, card);
    if let Some(parent) = card.parent_element() {
        resize.observe(&parent);
    }
    Some(resize)
}

/// A mutation observer for the parts of the card: a part added to or taken from it (its footer) changes the room the box has, though the box
/// itself may stand at its smallest height.
fn observe_changes(
    on_parts: &Closure<dyn FnMut()>,
    card: &web_sys::Element,
) -> Option<web_sys::MutationObserver> {
    let parts = web_sys::MutationObserver::new(on_parts.as_ref().unchecked_ref()).ok()?;
    let init = web_sys::MutationObserverInit::new();
    init.set_child_list(true);
    parts.observe_with_options(card, &init).ok()?;
    Some(parts)
}

/// Keep the scroll box of the card with the id `card_id` on whole rows. None when there is no such card.
pub fn watch_rows(card_id: &str) -> Option<RowFitWatch> {
    let card = element(card_id)?.closest(".dt").ok()??;
    let scroll = card
        .query_selector(".dt-scroll")
        .ok()??
        .dyn_into::<web_sys::HtmlElement>()
        .ok()?;
    let grid = card.query_selector(".dt-grid").ok()??;
    let window = web_sys::window()?;
    let frame_id = Rc::new(Cell::new(0));
    let (id, target) = (frame_id.clone(), scroll.clone());
    let frame = Closure::<dyn FnMut()>::new(move || {
        id.set(0);
        fit(&target);
    });
    let (win, frame_fn, id) = (window.clone(), frame.as_ref().clone(), frame_id.clone());
    let schedule = Rc::new(move || {
        if id.get() == 0 {
            id.set(
                win.request_animation_frame(frame_fn.unchecked_ref())
                    .unwrap_or(0),
            );
        }
    });
    let later = schedule.clone();
    let on_change = Closure::<dyn FnMut()>::new(move || later());
    let resize = observe_room(&on_change, &card, &scroll, &grid)?;
    let (seen, shell) = (resize.clone(), card.clone());
    let on_parts = Closure::<dyn FnMut()>::new(move || {
        observe_parts(&seen, &shell);
        schedule();
    });
    let parts = observe_changes(&on_parts, &card)?;
    window
        .add_event_listener_with_callback("resize", on_change.as_ref().unchecked_ref())
        .ok()?;
    fit(&scroll);
    Some(RowFitWatch {
        resize,
        parts,
        window,
        card: fill_card(&scroll),
        scroll,
        frame_id,
        _on_change: on_change,
        _on_parts: on_parts,
        _frame: frame,
    })
}
