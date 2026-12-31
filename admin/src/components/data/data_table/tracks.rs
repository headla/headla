//! The CSS grid of a list's visible columns, on a wide window and on a phone: a dragged or pinned column has its width in pixels, a
//! column whose content was measured is as wide as that content within its minimum and `MAX_WIDTH` (issue #248), and the rest share
//! the free space. The phone's grid leaves out the columns that are not on a phone (issue #380). Pure logic, so it is unit-tested.

use super::columns::{View, ViewCol, MAX_WIDTH, SELECT_WIDTH};
use super::types::Column;
use std::collections::HashMap;

/// The width in pixels the content of each column needs (its widest cell, the header included), by column key. Measured on the page,
/// never saved: it follows the rows that show.
pub type Needs = HashMap<String, u32>;

/// One track of the grid: its CSS, the narrowest it gets, and whether a phone draws it.
type Track = (String, u32, bool);

/// The grid for these columns. A measured column gets `minmax(min, need)`: the grid gives it its content's width when the card has
/// room and shares the room down to the minimums when it has not, so the rows never get wider than the card because of it. The last
/// column takes the rest of the row when nobody sized it and the content was measured, or when it holds buttons. A growing column
/// nobody measured shares the free space in proportion to its minimum (`minmax(173px,26fr)` for 260 px, issues #341 and #380); a
/// filler track takes the rest when nothing grows.
pub fn grid(cols: Vec<ViewCol>, defs: &[Column], selectable: bool, needs: &Needs) -> View {
    let mut tracks: Vec<Track> = vec![];
    if selectable {
        tracks.push((format!("{SELECT_WIDTH}px"), SELECT_WIDTH, true));
    }
    let mut grows = false;
    let last = cols.len().saturating_sub(1);
    for (n, c) in cols.iter().enumerate() {
        let def = &defs[c.index];
        let lo = if def.grow { floor(def) } else { def.min };
        let need = needs.get(&c.key).copied();
        let (track, least) = match (c.width, need) {
            (Some(w), _) => (format!("{w}px"), w),
            // A last column of buttons (no heading) ends at the card's edge, under the Columns button (issue #342); once the content is
            // measured, any last column nobody sized takes the rest of the row, so the buttons after it end at the edge too (issue #248).
            // A last column with a heading that grows, or whose content needs more than its minimum, shares the free room by that need, like the growing
            // columns before it: a plain "1fr" gave an email next to a wide name a twentieth of the room and cut it (issue #513 review).
            (None, Some(w)) if n == last && !c.label.trim().is_empty() && (w > lo || def.grow) => {
                grows = true;
                (minmax(lo, &share_of(lo, w)), lo)
            }
            (None, _) if n == last && (c.label.trim().is_empty() || !needs.is_empty()) => {
                grows = true;
                (minmax(lo, "1fr"), lo)
            }
            // A growing text column shares the free room in proportion to its content, so it is never narrower than the content
            // when the card has room (issue #496: the title was cut with room to spare).
            (None, Some(n)) if def.grow => {
                grows = true;
                (minmax(lo, &share_of(lo, n)), lo)
            }
            (None, Some(n)) => (content_track(lo, n), lo),
            (None, None) if def.grow => {
                grows = true;
                (grow_track(def), lo)
            }
            (None, None) => (format!("{}px", def.min), def.min),
        };
        tracks.push((track, least, !c.hidden_on_phone));
    }
    let filler = !cols.is_empty() && !grows;
    if filler {
        tracks.push(("minmax(0, 1fr)".into(), 0, true));
    }
    let ((template, min_width), (phone_template, phone_min_width)) =
        (join(&tracks, false), join(&tracks, true));
    View {
        cols,
        template,
        min_width,
        phone_template,
        phone_min_width,
        filler,
        selectable,
        handle: false,
        preview: false,
    }
}

/// The template of the tracks a window draws (a phone leaves some out), and the narrowest they get together.
fn join(tracks: &[Track], phone: bool) -> (String, u32) {
    let on: Vec<&Track> = tracks.iter().filter(|t| t.2 || !phone).collect();
    let template: Vec<&str> = on.iter().map(|t| t.0.as_str()).collect();
    (template.join(" "), on.iter().map(|t| t.1).sum())
}

/// Narrowest a growing column gets before the table scrolls sideways: a column up to 160 px (at the default text size) keeps its width, a wider one (a title)
/// gives up to a third of it, never below 160 px. Its text ends in "…" and its tooltip says the rest, where a sideways scroll would put
/// the last column under the pinned preview button (issue #380).
fn floor(col: &Column) -> u32 {
    let narrow = col.scaled(160);
    if col.min <= narrow {
        col.min
    } else {
        (col.min * 2 / 3).max(narrow)
    }
}

/// The track of a column as wide as its content: at least `lo`, at most what the content needs (never above `MAX_WIDTH`).
fn content_track(lo: u32, need: u32) -> String {
    let most = need.min(MAX_WIDTH).max(lo);
    if most == lo {
        format!("{lo}px")
    } else {
        minmax(lo, &format!("{most}px"))
    }
}

/// The share of the free room of a measured column, on the same scale as `grow_track` (a tenth of the width, so a measured and an
/// unmeasured column in one row split the room fairly): its content width (never above `MAX_WIDTH`, never under `lo`) over ten.
fn share_of(lo: u32, need: u32) -> String {
    format!("{}fr", (need.min(MAX_WIDTH).max(lo) / 10).max(1))
}

/// The track of a growing column: at least its floor, and a share of the free room in proportion to its minimum ("minmax(173px,26fr)" for 260).
fn grow_track(col: &Column) -> String {
    let share = (col.min / 10).max(1);
    minmax(floor(col), &format!("{share}fr"))
}

/// A track from `min` pixels up to `most` (a length or a share): "minmax(150px,263px)".
fn minmax(min: u32, most: &str) -> String {
    ["minmax(", &min.to_string(), "px,", most, ")"].concat()
}

#[cfg(test)]
#[path = "tracks_tests.rs"]
pub(super) mod tests;
