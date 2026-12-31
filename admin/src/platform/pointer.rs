//! Pointer capture: while a finger, pen or mouse drags something, every move and the release go to the element
//! that took the pointer, even outside it (issue #247: a slider follows a drag that leaves its track).

use super::dom::element;

/// Send the moves and the release of pointer `pointer` to the element `id` until it is let go.
pub fn capture(id: &str, pointer: i32) {
    if let Some(el) = element(id) {
        let _ = el.set_pointer_capture(pointer);
    }
}
