//! Scrolling a list so that one of its options lies on a chosen row (issue #250: the picker of a time puts its chosen hour and
//! its chosen minute on the row the colon is level with). The list pads its top with two rows, so the first option of the list
//! sits on the row that the chosen option is moved to. The browser is called here only.

use super::dom::element;
use wasm_bindgen::JsCast;

/// Scrolls the list `list` so that its option `option` lies where the first option of the list lies at rest (the list's top
/// padding). Nothing happens when either element is missing.
pub fn centre_option(list: &str, option: &str) {
    let (Some(list), Some(option)) = (element(list), element(option)) else {
        return;
    };
    let first = list
        .first_element_child()
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
    if let Some(first) = first {
        list.set_scroll_top((option.offset_top() - first.offset_top()).max(0));
    }
}

/// Scrolls the list `list` as little as needed for its option `option` to be seen whole (the global search's chosen hit, issue #29). The
/// list is the offset parent of its options (`position: relative`). Nothing happens when either element is missing.
pub fn keep_in_view(list: &str, option: &str) {
    let (Some(list), Some(option)) = (element(list), element(option)) else {
        return;
    };
    let (top, height) = (option.offset_top(), option.offset_height());
    let (seen, room) = (list.scroll_top(), list.client_height());
    if top < seen {
        list.set_scroll_top(top);
    } else if top + height > seen + room {
        list.set_scroll_top(top + height - room);
    }
}

/// Scrolls the page, as little as needed, so that `room` pixels are free under the element `id` (a menu on a phone opens downwards
/// and does not cover the words above its button, #914). The element stays at least 80 px under the top of the window, so the header
/// does not cover it. Nothing happens when it has the room already or is missing.
pub fn make_room_below(id: &str, room: f64) {
    let Some(el) = element(id) else { return };
    let (Some(window), r) = (web_sys::window(), el.get_bounding_client_rect()) else {
        return;
    };
    let height = window
        .inner_height()
        .ok()
        .and_then(|h| h.as_f64())
        .unwrap_or(0.0);
    let by = (r.bottom() + room - height).min(r.top() - 80.0);
    if by < 1.0 {
        return;
    }
    // Each ancestor that can scroll takes what it can; what it could not move (it was at its end already) goes on to the next one, and the
    // window takes the rest.
    let mut left = by.ceil();
    let mut parent = el.parent_element();
    while let Some(p) = parent {
        let style = window.get_computed_style(&p).ok().flatten();
        let overflow = style
            .and_then(|s| s.get_property_value("overflow-y").ok())
            .unwrap_or_default();
        if matches!(overflow.as_str(), "auto" | "scroll") && p.scroll_height() > p.client_height() {
            let before = el.get_bounding_client_rect().top();
            p.set_scroll_top(p.scroll_top() + left as i32);
            left -= before - el.get_bounding_client_rect().top();
            if left < 1.0 {
                return;
            }
        }
        parent = p.parent_element();
    }
    window.scroll_by_with_x_and_y(0.0, left);
}
