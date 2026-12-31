//! Where a popover goes: plain arithmetic ([`place`], unit-tested) and the few DOM reads it needs
//! (`crate::platform`: the box of the trigger, the size of the window, focus). Below the trigger when the popover
//! fits, above it when it does not, and, when neither side has room, on the side with more room
//! with a height limit so it scrolls (issue #99).

/// Space kept between a popover and the edge of the window.
pub(super) const MARGIN: f64 = 8.0;
/// Space between the trigger and the popover.
pub(super) const GAP: f64 = 6.0;

pub use crate::platform::measure::Rect;

/// Which edge of the trigger the popover lines up with.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align {
    /// Left edges together (the popover grows to the right).
    Start,
    /// Right edges together (the popover grows to the left, as menus at the right of a page do).
    End,
    /// Centred on the trigger (tooltips).
    Center,
}

/// Where the popover goes and how tall it may be.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement {
    pub left: f64,
    pub top: f64,
    /// Set when the popover is taller than the room: it scrolls inside this height.
    pub max_height: Option<f64>,
    pub above: bool,
    /// Above its trigger: how far its bottom edge is from the bottom of the window. The popover is held by that edge, so one that
    /// gets shorter after it was placed (a list a search narrows, issue #393) stays against its trigger.
    pub bottom: Option<f64>,
}

/// Place a popover of `size` (width, height) against `anchor` in a window of `viewport`.
pub fn place(
    anchor: Rect,
    size: (f64, f64),
    viewport: (f64, f64),
    align: Align,
    prefer_above: bool,
) -> Placement {
    let (w, h) = size;
    let (vw, vh) = viewport;
    let wanted = match align {
        Align::Start => anchor.x,
        Align::End => anchor.x + anchor.w - w,
        Align::Center => anchor.x + (anchor.w - w) / 2.0,
    };
    let left = wanted.min(vw - MARGIN - w).max(MARGIN);
    let below = (vh - MARGIN - (anchor.y + anchor.h + GAP)).max(0.0);
    let above = (anchor.y - GAP - MARGIN).max(0.0);
    let fits_below = h <= below;
    let fits_above = h <= above;
    let go_above = match (fits_below, fits_above) {
        (true, true) => prefer_above,
        (true, false) => false,
        (false, true) => true,
        (false, false) => above > below,
    };
    let room = if go_above { above } else { below };
    let (height, max_height) = if h <= room {
        (h, None)
    } else {
        (room, Some(room))
    };
    let top = if go_above {
        anchor.y - GAP - height
    } else {
        anchor.y + anchor.h + GAP
    };
    Placement {
        left,
        top,
        max_height,
        above: go_above,
        bottom: go_above.then_some(vh - (anchor.y - GAP)),
    }
}

pub(super) use crate::platform::dom::element;
pub use crate::platform::focus::focus;
pub(super) use crate::platform::focus::{focus_in, move_in_menu};
pub use crate::platform::measure::rect_of;
pub(super) use crate::platform::measure::viewport;

#[cfg(test)]
#[path = "popover_tests.rs"]
mod tests;
