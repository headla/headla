//! How the popover of a date range is left: finish with a range (the two days are saved and the focus goes
//! back to the button), or clear it.

use crate::components::focus;
use dioxus::prelude::*;
use headla_core::time::Date;

/// The two ways out of the popover: finish with a range, or clear it.
pub(super) fn exits(
    onchange: EventHandler<(String, String)>,
    (open, anchor): (Signal<bool>, Signal<Option<Date>>),
    button: String,
) -> (EventHandler<(Date, Date)>, EventHandler<()>) {
    let (mut open, mut anchor, mut open_clear) = (open, anchor, open);
    let finish = EventHandler::new(move |(a, b): (Date, Date)| {
        onchange.call((a.iso(), b.iso()));
        open.set(false);
        anchor.set(None);
        focus(&button);
    });
    let clear = EventHandler::new(move |()| {
        onchange.call((String::new(), String::new()));
        open_clear.set(false);
    });
    (finish, clear)
}
