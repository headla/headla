//! The pointer handlers a body row has while its list is sortable by hand (issue #490): a press (a long press picks the row up on a
//! phone), the moves and the end of the press, and the clicks of a row (a click that ends a drag opens nothing).

use super::keys::opens_here;
use crate::components::{Sortable, Start};
use crate::platform::events::{on_control, on_control_pointer};
use crate::platform::location::open_tab;
use crate::router::Route;
use dioxus::prelude::*;

/// A handler of one pointer event of a row.
pub type Handler = Option<Box<dyn FnMut(PointerEvent)>>;

/// The handlers of one row; each is `None` when the list is not sortable by hand.
pub struct RowDrag {
    pub grab: Handler,
    pub slide: Handler,
    pub lift: Handler,
    pub abort: Handler,
    /// The list, to ask whether a click is the end of a drag.
    pub list: Option<Sortable>,
}

impl RowDrag {
    /// The handlers of the row `id` (its element id is `element`) of `list`.
    pub fn of(list: Option<Sortable>, id: &str, element: String) -> Self {
        let boxed = |f: Option<_>| f.map(|f: Box<dyn FnMut(PointerEvent)>| f);
        Self {
            grab: boxed(
                list.as_ref()
                    .map(|s| Box::new(s.on_down(id.to_string(), element, Start::LongPress)) as _),
            ),
            slide: boxed(list.as_ref().map(|s| Box::new(s.on_move()) as _)),
            lift: boxed(list.as_ref().map(|s| Box::new(s.on_up()) as _)),
            abort: boxed(list.as_ref().map(|s| Box::new(s.on_cancel()) as _)),
            list,
        }
    }
}

/// The click on a row: nothing after a drag, nothing on a control inside the row, else the row's page opens (in a new tab with a
/// modifier key) or, for a row without a page, the row becomes active.
pub fn row_click(
    page: Option<Route>,
    after_drag: Option<Sortable>,
    id: String,
    on_open: EventHandler<String>,
    on_active: EventHandler<String>,
) -> impl FnMut(MouseEvent) + 'static {
    move |e: MouseEvent| match &page {
        _ if after_drag.as_ref().is_some_and(Sortable::swallow_click) => {}
        // A control inside the row (a link, a button) has its own click.
        Some(_) if on_control(&e) => {}
        Some(route) => {
            let m = e.modifiers();
            if opens_here(m.ctrl(), m.meta(), m.shift(), m.alt()) {
                on_open.call(id.clone());
            } else {
                open_tab(&route.path());
            }
        }
        None => on_active.call(id.clone()),
    }
}

/// A middle click opens the page of the row in a new tab, as a link does (not when it hits a control inside the row).
pub fn row_aux(page: Option<Route>) -> impl FnMut(PointerEvent) + 'static {
    move |e: PointerEvent| {
        let Some(route) = &page else { return };
        if e.trigger_button() == Some(dioxus::html::input_data::MouseButton::Auxiliary)
            && !on_control_pointer(&e)
        {
            e.prevent_default();
            open_tab(&route.path());
        }
    }
}
