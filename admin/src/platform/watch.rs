//! Watching what a list shows: a callback whenever the cells of a data table's grid change (rows or cells added or removed, other text,
//! an image with another source, or an image that has loaded), so the widths of its columns are measured again (issue #248). The
//! grid's own classes and styles, which its layout changes, are not watched, so measuring cannot set itself off again. The window's size is
//! watched too, for a popover that measures where its button stands (issue #914), and the fragment of the address, for a link that is opened
//! in the tab that already shows its page (issue #1501).

use super::dom::element;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// A watch on a grid; it stops when dropped.
pub struct GridWatch {
    observer: web_sys::MutationObserver,
    grid: web_sys::Element,
    on_change: Closure<dyn FnMut()>,
}

impl Drop for GridWatch {
    fn drop(&mut self) {
        self.observer.disconnect();
        let _ = self.grid.remove_event_listener_with_callback_and_bool(
            "load",
            self.on_change.as_ref().unchecked_ref(),
            true,
        );
    }
}

/// Call `on_change` whenever what the grid around the header cell `head_id` shows changes. None when there is no such grid.
pub fn watch_grid(head_id: &str, on_change: impl FnMut() + 'static) -> Option<GridWatch> {
    let grid = element(head_id)?.closest(".dt-grid").ok()??;
    let on_change = Closure::<dyn FnMut()>::new(on_change);
    let observer = web_sys::MutationObserver::new(on_change.as_ref().unchecked_ref()).ok()?;
    let init = web_sys::MutationObserverInit::new();
    init.set_child_list(true);
    init.set_subtree(true);
    init.set_character_data(true);
    // Of the attributes only an image's source changes what a cell shows.
    init.set_attribute_filter(&js_sys::Array::of1(&JsValue::from_str("src")));
    observer.observe_with_options(&grid, &init).ok()?;
    // An image that loads takes its width only then; `load` does not bubble, so it is caught on its way down.
    let _ = grid.add_event_listener_with_callback_and_bool(
        "load",
        on_change.as_ref().unchecked_ref(),
        true,
    );
    Some(GridWatch {
        observer,
        grid,
        on_change,
    })
}

/// A watch on an event of the window; it stops when dropped.
pub struct WindowWatch {
    event: &'static str,
    window: web_sys::Window,
    on_change: Closure<dyn FnMut()>,
}

impl Drop for WindowWatch {
    fn drop(&mut self) {
        let _ = self.window.remove_event_listener_with_callback(
            self.event,
            self.on_change.as_ref().unchecked_ref(),
        );
    }
}

/// Call `on_change` whenever the window changes size. None when there is no window.
pub fn watch_resize(on_change: impl FnMut() + 'static) -> Option<WindowWatch> {
    watch_window("resize", on_change)
}

/// Call `on_change` whenever the fragment of the address changes while the page stays: the browser loads nothing then. None when there is
/// no window.
pub fn watch_hash(on_change: impl FnMut() + 'static) -> Option<WindowWatch> {
    watch_window("hashchange", on_change)
}

fn watch_window(event: &'static str, on_change: impl FnMut() + 'static) -> Option<WindowWatch> {
    let window = web_sys::window()?;
    let on_change = Closure::<dyn FnMut()>::new(on_change);
    window
        .add_event_listener_with_callback(event, on_change.as_ref().unchecked_ref())
        .ok()?;
    Some(WindowWatch {
        event,
        window,
        on_change,
    })
}
