//! What a sortable list knows while an item is held: which one, where it began and where it would land (issue #490).

use dioxus::prelude::*;

/// The way the list runs: rows go down the page, the headers of a table go across it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    Vertical,
    Horizontal,
}

/// How a press on an item picks it up.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Start {
    /// At once: the press is on a handle.
    Now,
    /// After the pointer has moved a few pixels, so that a click on what is inside still works (a column header with its sort button).
    Distance,
    /// After a finger has rested on it for a moment; a mouse never picks up this way (a row on a phone).
    LongPress,
}

/// The item that is held.
#[derive(Clone, PartialEq, Debug)]
pub struct Held {
    pub id: String,
    /// Where it was, and where it lands if it is let go now (places in the list).
    pub from: usize,
    pub to: usize,
    /// The pointer along the axis now, and where it was when the item was picked up (window coordinates).
    pub pointer: f64,
    pub start: f64,
    /// How far the list has scrolled since, so that the item stays under the pointer.
    pub scrolled: f64,
    /// The box of the item along the axis when it was picked up (window coordinates), and how far it is drawn from its resting place:
    /// in the gap where it would land, so that it never lies over a neighbour and the drop line runs along its edge.
    pub home: (f64, f64),
    pub snap: f64,
    /// Picked up with the keyboard: it does not follow a pointer; the drop line shows where it lands.
    pub keyboard: bool,
}

impl Held {
    /// How far the item is drawn from its place, in pixels.
    pub fn shift(&self) -> f64 {
        if self.keyboard {
            0.0
        } else {
            self.snap
        }
    }
}

/// A press that has not picked an item up yet.
#[derive(Clone, PartialEq, Debug)]
pub struct Pending {
    pub id: String,
    pub x: f64,
    pub y: f64,
    pub pointer: i32,
    /// The element that takes the pointer once the item is held.
    pub element: String,
    pub how: Start,
}

/// What a drop tells the page.
#[derive(Clone, PartialEq, Debug)]
pub struct Dropped {
    pub id: String,
    /// The place the item took in the list that was shown.
    pub to: usize,
    /// The ids of the list that was shown, in the new order.
    pub order: Vec<String>,
}

/// What a list tells the sortable: its items in the order shown, their names (for what a screen reader is told), how to find each
/// item on the page (the id of its element is `prefix` and the item's id), the axis, how many first items never move, and what a drop does.
#[derive(Clone, PartialEq)]
pub struct Config {
    pub ids: Vec<String>,
    pub labels: Vec<String>,
    pub prefix: String,
    pub axis: Axis,
    pub locked: usize,
    pub on_drop: EventHandler<Dropped>,
}

/// The state of one sortable list: its configuration and the signals of the press, the held item and the last thing said.
#[derive(Clone, PartialEq)]
pub struct Sortable {
    pub cfg: Config,
    pub held: Signal<Option<Held>>,
    pub pending: Signal<Option<Pending>>,
    pub said: Signal<String>,
    /// A drag has just ended: the click the browser sends after it opens nothing.
    pub quiet: Signal<bool>,
}

/// The state of a sortable list, with the `cfg` of this drawing.
pub fn use_sortable(cfg: Config) -> Sortable {
    Sortable {
        cfg,
        held: use_signal(|| None),
        pending: use_signal(|| None),
        said: use_signal(String::new),
        quiet: use_signal(|| false),
    }
}
