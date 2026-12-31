//! The arithmetic of a sortable list (issue #490): which place a dragged item is over, how fast the list scrolls when the item is held near
//! its edge, the new order after a move, and how an order of the rows on the screen fits into the whole list. Pure code, unit-tested.

/// The width of the strip along the edge of the list in which a held item makes the list scroll, in pixels.
const EDGE: f64 = 56.0;

/// The most the list scrolls in one tick (every 16 ms), in pixels.
const FASTEST: f64 = 18.0;

/// The place a dragged item takes when it is let go with the pointer at `pos`: the number of the other items whose middle is before
/// `pos`, never before the `locked` first places and never past the last. `spans` are the start and end of every item along the axis
/// (none for one that is not on the page); `held` is the dragged one, which is not counted.
pub fn slot_at(spans: &[Option<(f64, f64)>], held: usize, pos: f64, locked: usize) -> usize {
    let before = spans
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != held)
        .filter(|(_, s)| s.is_some_and(|(a, b)| (a + b) / 2.0 < pos))
        .count();
    before.clamp(locked, spans.len().saturating_sub(1).max(locked))
}

/// How far a held item `from` is drawn from its resting place (positive: towards the end) so that it fills the gap the items it passes
/// leave where it would land at `to`: it never lies over a neighbour, and the drop line runs along its edge. Zero when it stays or one
/// of the two is not on the page.
pub fn snap_shift(spans: &[Option<(f64, f64)>], from: usize, to: usize) -> f64 {
    let (Some(Some((top, bottom))), Some(Some((a, b)))) = (spans.get(from), spans.get(to)) else {
        return 0.0;
    };
    match to.cmp(&from) {
        std::cmp::Ordering::Less => a - top,
        std::cmp::Ordering::Greater => b - (bottom - top) - top,
        std::cmp::Ordering::Equal => 0.0,
    }
}

/// How far the item at `place` steps aside (positive: towards the end) while the item that came from `from` would land at `to`: the
/// items it passes make room of its `size`, so that none of them is hidden under it.
pub fn gap_step(from: usize, to: usize, size: f64, place: usize) -> f64 {
    if to < from && (to..from).contains(&place) {
        size
    } else if to > from && (from + 1..=to).contains(&place) {
        -size
    } else {
        0.0
    }
}

/// How far the list scrolls in one tick for a pointer at `pos` over the visible part from `lo` to `hi`: negative towards the start, zero
/// away from the edges, faster the closer to the edge (and beyond it).
pub fn edge_speed(pos: f64, lo: f64, hi: f64) -> f64 {
    let zone = EDGE.min((hi - lo) / 2.0).max(1.0);
    if pos < lo + zone {
        -FASTEST * ((lo + zone - pos) / zone).clamp(0.0, 1.0)
    } else if pos > hi - zone {
        FASTEST * ((pos - (hi - zone)) / zone).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// `order` with `id` moved to the place `to` (kept inside the list); none when it is not there or does not change place.
pub fn moved(order: &[String], id: &str, to: usize) -> Option<Vec<String>> {
    let from = order.iter().position(|i| i == id)?;
    let to = to.min(order.len() - 1);
    if from == to {
        return None;
    }
    let mut next = order.to_vec();
    let item = next.remove(from);
    next.insert(to, item);
    Some(next)
}

/// The place after a key of the keyboard: `step` places on (negative: back), kept between the `locked` first places and the last.
pub fn stepped(at: usize, step: i32, len: usize, locked: usize) -> usize {
    let to = i64::try_from(at).unwrap_or(0) + i64::from(step);
    let last = i64::try_from(len.saturating_sub(1)).unwrap_or(0);
    usize::try_from(to.clamp(i64::try_from(locked).unwrap_or(0).min(last), last)).unwrap_or(at)
}

/// The whole list `full` when the rows on the screen (`shown`, in the order they were) are put in the order `now`: the rows take the
/// places the rows had, so what is not on the screen (the other pages, what a search hides) stays where it is.
pub fn in_whole(full: &[String], shown: &[String], now: &[String]) -> Vec<String> {
    let mut next = now.iter();
    full.iter()
        .map(|id| {
            if shown.contains(id) {
                next.next().cloned().unwrap_or_else(|| id.clone())
            } else {
                id.clone()
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "math_tests.rs"]
mod tests;
