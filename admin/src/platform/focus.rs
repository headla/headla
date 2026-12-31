//! Moving the keyboard focus: to an element, to the first or last focusable one inside another, to the next
//! item of a menu, to the first element a selector finds; keeping it inside a dialog and giving it back.

use super::dom::element;
use wasm_bindgen::JsCast;

/// Everything inside a container the keyboard can reach.
const FOCUSABLE: &str = "button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), a[href], [tabindex]:not([tabindex='-1'])";

/// The focusable elements of the container `id`, in order.
fn focusables(id: &str) -> Vec<web_sys::HtmlElement> {
    let Some(container) = element(id) else {
        return vec![];
    };
    let Ok(list) = container.query_selector_all(FOCUSABLE) else {
        return vec![];
    };
    (0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::HtmlElement>().ok())
        .collect()
}

/// Where the keyboard focus is, as far as a dialog that keeps Tab inside cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Nowhere, or on the dialog itself.
    Outside,
    /// On the focusable element at this place of the list.
    At(usize),
    /// On something else (a part of the page that is not in the list).
    Elsewhere,
}

/// Where Tab goes from `place` so that it stays inside a list of `count` focusable elements: the first after the last (Shift: the
/// last before the first), and into the list from outside; none when the browser's own move stays inside.
pub fn wrap_to(place: Place, count: usize, shift: bool) -> Option<usize> {
    let last = count.checked_sub(1)?;
    let (edge, target) = if shift { (0, last) } else { (last, 0) };
    match place {
        Place::Outside => Some(target),
        Place::At(i) if i == edge => Some(target),
        Place::At(_) | Place::Elsewhere => None,
    }
}

/// Keep Tab (or Shift+Tab) inside the container `id`: true when the focus was moved, so the caller stops the browser's own move. When
/// nothing in it can take the focus (a dialog that waits), the container itself has it.
pub fn keep_inside(id: &str, shift: bool) -> bool {
    let all = focusables(id);
    if all.is_empty() {
        focus(id);
        return true;
    }
    let active = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element());
    let place = match active {
        None => Place::Outside,
        Some(a) if a.id() == id => Place::Outside,
        Some(a) => all
            .iter()
            .position(|el| a == *el.as_ref())
            .map_or(Place::Elsewhere, Place::At),
    };
    match wrap_to(place, all.len(), shift) {
        Some(to) => {
            let _ = all[to].focus();
            true
        }
        None => false,
    }
}

/// Focus the focusable element of the container `id` at `skip` (the first ones, such as a close button, can be skipped), else
/// the first, else the container itself.
pub fn focus_into(id: &str, skip: usize) {
    let all = focusables(id);
    match all.get(skip).or_else(|| all.first()) {
        Some(target) => {
            let _ = target.focus();
        }
        None => focus(id),
    }
}

/// Focus a dialog that has just opened: its first field when it has one (past any tabs, links or buttons above it), else its
/// close button, its first focusable element (#406).
pub fn focus_dialog(id: &str) {
    match element(id).and_then(|el| first_field(el.as_ref())) {
        Some(field) => {
            let _ = field.focus();
        }
        None => focus_into(id, 0),
    }
}

/// Where the keyboard focus was, to give it back later.
#[derive(Clone, Debug, Default)]
pub struct FocusMark(Option<web_sys::Element>);

/// Note where the focus is now.
pub fn remember() -> FocusMark {
    FocusMark(
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element()),
    )
}

impl FocusMark {
    /// Give the focus back to the element that had it (nothing when there was none, or it is gone).
    pub fn restore(&self) {
        if let Some(el) = self
            .0
            .clone()
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
        {
            let _ = el.focus();
        }
    }
}

/// The first control of a container a person can type in or pick from, that is drawn.
pub(super) fn first_field(root: &web_sys::Element) -> Option<web_sys::HtmlElement> {
    let list = root
        .query_selector_all("input:not([type=hidden]):not([disabled]), select:not([disabled]), textarea:not([disabled])")
        .ok()?;
    (0..list.length())
        .filter_map(|i| list.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::HtmlElement>().ok())
        .find(|el| el.offset_parent().is_some())
}

/// Focus the element `id`.
pub fn focus(id: &str) {
    if let Some(el) = element(id) {
        let _ = el.focus();
    }
}

/// The first element of the page a CSS selector finds.
fn first(selector: &str) -> Option<web_sys::HtmlElement> {
    use wasm_bindgen::JsCast;
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector(selector).ok().flatten())
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
}

/// Focus the first element a CSS selector finds (the day the calendar moved to).
pub fn focus_selector(selector: &str) {
    focus_found(selector);
}

/// Focus the first element a CSS selector finds and say whether there was one (a page without a search box gives the `/` key back).
pub fn focus_found(selector: &str) -> bool {
    first(selector).is_some_and(|el| el.focus().is_ok())
}

/// Focus the first (or last) shown element of `selector` inside `id`, else the element itself. One that is not drawn (a phone's close
/// button on a wide window) cannot take the focus, so it is passed over.
pub fn focus_in(id: &str, selector: &str, last: bool) {
    use wasm_bindgen::JsCast;
    let Some(el) = element(id) else { return };
    let shown: Vec<web_sys::HtmlElement> = el.query_selector_all(selector).map_or(vec![], |list| {
        (0..list.length())
            .filter_map(|i| list.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
            .filter(|e| {
                let r = e.get_bounding_client_rect();
                r.width() > 0.0 || r.height() > 0.0
            })
            .collect()
    });
    let found = if last { shown.last() } else { shown.first() };
    let _ = found.unwrap_or(&el).focus();
}

/// Move the focus to the next (`delta` 1) or previous (-1) item of a menu, around the ends; a disabled item is passed over.
pub fn move_in_menu(id: &str, delta: i32) {
    use wasm_bindgen::JsCast;
    let Some(el) = element(id) else { return };
    let Ok(list) = el.query_selector_all("[role=menuitem]:not(:disabled)") else {
        return;
    };
    let n = list.length() as i32;
    if n == 0 {
        return;
    }
    let active = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element());
    let at = (0..n)
        .find(|i| {
            let node = list.item(*i as u32);
            let (a, b) = (
                node.and_then(|x| x.dyn_into::<web_sys::Element>().ok()),
                &active,
            );
            a.is_some() && a == *b
        })
        .unwrap_or(if delta > 0 { -1 } else { 0 });
    let to = (at + delta).rem_euclid(n);
    if let Some(t) = list
        .item(to as u32)
        .and_then(|x| x.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = t.focus();
    }
}

#[cfg(test)]
#[path = "focus_tests.rs"]
mod tests;
