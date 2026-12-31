//! The browser's part of putting a list in order by dragging (issue #490): where the items are on the screen, the area that scrolls
//! when an item is held near its edge, and the touch scroll that is held off while an item is held.

use super::dom::element;
use std::cell::RefCell;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

type Handler = Closure<dyn FnMut(web_sys::Event)>;

thread_local! {
    static HOLD: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

/// The start and the end of the box of each element `prefix` + id along the axis (top and bottom, or left and right), in window
/// coordinates; none for an element that is not on the page.
pub fn spans(prefix: &str, ids: &[String], vertical: bool) -> Vec<Option<(f64, f64)>> {
    ids.iter()
        .map(|id| {
            element(&format!("{prefix}{id}")).map(|el| {
                let r = el.get_bounding_client_rect();
                // Where the item rests: the step aside or the pull of the pointer it is drawn with is taken off again.
                let moved = applied_shift(&el);
                if vertical {
                    (r.top() - moved, r.bottom() - moved)
                } else {
                    (r.left() - moved, r.right() - moved)
                }
            })
        })
        .collect()
}

/// How far the style of `el` moves it along its axis now (`--sort-shift` of the held item, `--sort-gap` of one that steps aside).
fn applied_shift(el: &web_sys::HtmlElement) -> f64 {
    let style = el.style();
    ["--sort-shift", "--sort-gap"]
        .iter()
        .filter_map(|name| style.get_property_value(name).ok())
        .find_map(|v| v.trim().trim_end_matches("px").parse::<f64>().ok())
        .unwrap_or(0.0)
}

/// The nearest ancestor of `el` that scrolls along the axis.
fn scroller(el: &web_sys::HtmlElement, vertical: bool) -> Option<web_sys::Element> {
    let window = web_sys::window()?;
    let property = if vertical { "overflow-y" } else { "overflow-x" };
    let mut at = el.parent_element();
    while let Some(parent) = at {
        let overflow = window
            .get_computed_style(&parent)
            .ok()
            .flatten()
            .and_then(|s| s.get_property_value(property).ok())
            .unwrap_or_default();
        let room = if vertical {
            parent.scroll_height() > parent.client_height()
        } else {
            parent.scroll_width() > parent.client_width()
        };
        if room && (overflow == "auto" || overflow == "scroll") {
            return Some(parent);
        }
        at = parent.parent_element();
    }
    None
}

/// The part of the screen along the axis in which the element `id` can be seen: its scrolling area, else the window.
pub fn view_edges(id: &str, vertical: bool) -> (f64, f64) {
    let area = element(id).and_then(|el| scroller(&el, vertical));
    if let Some(area) = area {
        let r = area.get_bounding_client_rect();
        return if vertical {
            (r.top(), r.bottom())
        } else {
            (r.left(), r.right())
        };
    }
    let (w, h) = super::measure::viewport();
    (0.0, if vertical { h } else { w })
}

/// Scroll the area of the element `id` by `delta` pixels along the axis; how far it did scroll (less at its end).
pub fn scroll_by(id: &str, vertical: bool, delta: f64) -> f64 {
    let Some(el) = element(id) else { return 0.0 };
    let Some(area) = scroller(&el, vertical) else {
        return 0.0;
    };
    let before = if vertical {
        f64::from(area.scroll_top())
    } else {
        f64::from(area.scroll_left())
    };
    let to = (before + delta).round() as i32;
    if vertical {
        area.set_scroll_top(to);
    } else {
        area.set_scroll_left(to);
    }
    let after = if vertical {
        f64::from(area.scroll_top())
    } else {
        f64::from(area.scroll_left())
    };
    after - before
}

/// While an item is held, a finger that moves must not scroll the page: hold the touch scroll off (`on`), or let it go. Doing it
/// twice changes nothing.
pub fn hold_page(on: bool) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    HOLD.with(|slot| {
        let mut slot = slot.borrow_mut();
        match (on, slot.take()) {
            (true, None) => {
                let handler: Handler = Closure::new(|e: web_sys::Event| e.prevent_default());
                let options = web_sys::AddEventListenerOptions::new();
                options.set_passive(false);
                if document
                    .add_event_listener_with_callback_and_add_event_listener_options(
                        "touchmove",
                        handler.as_ref().unchecked_ref(),
                        &options,
                    )
                    .is_ok()
                {
                    *slot = Some(handler);
                }
            }
            (true, Some(handler)) => *slot = Some(handler),
            (false, Some(handler)) => {
                let _ = document.remove_event_listener_with_callback(
                    "touchmove",
                    handler.as_ref().unchecked_ref(),
                );
            }
            (false, None) => {}
        }
    });
}
