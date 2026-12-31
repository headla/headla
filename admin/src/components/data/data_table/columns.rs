//! Column state of a list: order, width, visibility and pinning, and the CSS
//! grid they produce. Pure logic (no Dioxus), so it is unit-tested.

use super::pins;
use super::text_size;
use super::tracks::{grid, Needs};
use super::types::Column;
use serde::{Deserialize, Serialize};

/// Width of the checkbox column.
pub const SELECT_WIDTH: u32 = 44;
/// Width of the column of the preview button, at the end of a row: the 44 px target, and 16 px from the card's edge (issue #268).
pub const PREVIEW_WIDTH: u32 = 60;
/// Widest a column can be dragged.
pub const MAX_WIDTH: u32 = 800;

fn yes() -> bool {
    true
}

/// One column as the user left it.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct ColState {
    pub key: String,
    /// Pixels a person set, or the width the column had when it was pinned; None = as wide as the content (`tracks.rs`).
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default = "yes")]
    pub visible: bool,
    /// Stays visible at the left while the table scrolls sideways.
    #[serde(default)]
    pub pinned: bool,
}

/// Every column of a list, in the user's order (hidden ones included).
#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
pub struct ColumnLayout {
    #[serde(default)]
    pub columns: Vec<ColState>,
    /// The text size the widths in `columns` are for, in percent of the default; 0 is the default size and is not saved (issue #1321).
    /// `reconcile` scales the widths to the size of the columns it is given, so a pinned column keeps the room its words need.
    #[serde(default, skip_serializing_if = "text_size::is_default")]
    pub percent: u32,
}

/// A visible column, ready to draw.
#[derive(Clone, PartialEq, Debug)]
pub struct ViewCol {
    /// Position in the `columns` the page gave the table.
    pub index: usize,
    pub key: String,
    pub label: String,
    pub sortable: bool,
    pub numeric: bool,
    pub pinned: bool,
    /// The last of the pinned columns: it gets the shadow.
    pub last_pinned: bool,
    /// Not drawn on a phone (`Column::hidden_on_phone`).
    pub hidden_on_phone: bool,
    /// Distance from the start of the row while pinned.
    pub left: Option<u32>,
    /// The same on a phone, where the columns that are not on a phone take no room; None for such a column (issue #380).
    pub phone_left: Option<u32>,
    /// The last of the pinned columns a phone draws.
    pub phone_last_pinned: bool,
    pub width: Option<u32>,
}

/// What the table draws: the visible columns and the grid they sit on.
#[derive(Clone, PartialEq, Debug)]
pub struct View {
    pub cols: Vec<ViewCol>,
    /// `grid-template-columns` for the header and every row.
    pub template: String,
    /// Narrowest the rows can get before the table scrolls sideways.
    pub min_width: u32,
    /// The same two on a phone, without the columns that are not on a phone (issue #380).
    pub phone_template: String,
    pub phone_min_width: u32,
    /// Every column has a fixed width: an empty cell takes the rest of the row.
    pub filler: bool,
    pub selectable: bool,
    /// The leading column holds the handle of each row (the rows are put in order by hand, issue #490) in place of a checkbox.
    pub handle: bool,
    /// A column at the end of every row holds the preview button.
    pub preview: bool,
}

impl View {
    /// The same grid with a column at the end for the preview button of each row.
    pub fn with_preview(mut self) -> View {
        if !self.preview {
            self.template = format!("{} {PREVIEW_WIDTH}px", self.template);
            self.phone_template = format!("{} {PREVIEW_WIDTH}px", self.phone_template);
            self.min_width += PREVIEW_WIDTH;
            self.phone_min_width += PREVIEW_WIDTH;
            self.preview = true;
        }
        self
    }
}

/// The narrowest and the widest a column with the minimum `min` may be set to, given the width `now` it has: `min` and `MAX_WIDTH`, but a
/// column that is narrower or wider already (a pin keeps the width it finds) does not jump to them (issue #1213).
pub(super) fn limits(min: u32, now: Option<u32>) -> (u32, u32) {
    let now = now.unwrap_or(min);
    (min.min(now), MAX_WIDTH.max(min).max(now))
}

fn min_of(cols: &[Column], key: &str) -> u32 {
    cols.iter().find(|c| c.key == key).map_or(60, |c| c.min)
}

impl ColumnLayout {
    /// The columns as the page defines them.
    pub fn from_defaults(cols: &[Column]) -> ColumnLayout {
        ColumnLayout {
            percent: text_size::stored(cols.first().map_or(100, |c| c.percent)),
            columns: cols
                .iter()
                .map(|c| ColState {
                    key: c.key.clone(),
                    width: None,
                    visible: c.visible,
                    pinned: false,
                })
                .collect(),
        }
    }

    /// Fit saved settings to the columns the page has now: forget columns that are gone, add new ones at the end, and never hide every
    /// column. The widths and their text size stay as saved: the size of the text is not known until the page draws.
    pub(super) fn fit(self, cols: &[Column]) -> ColumnLayout {
        let saved = self.percent;
        let mut out: Vec<ColState> = vec![];
        for st in self.columns {
            let known = cols.iter().any(|c| c.key == st.key);
            if known && !out.iter().any(|o| o.key == st.key) {
                out.push(st);
            }
        }
        let missing: Vec<&Column> = cols
            .iter()
            .filter(|c| !out.iter().any(|o| o.key == c.key))
            .collect();
        for c in missing {
            out.push(ColState {
                key: c.key.clone(),
                width: None,
                visible: c.visible,
                pinned: false,
            });
        }
        // A column with no name is not in the Columns menu (issue #489), so a saved hidden or pinned state could never be undone there.
        for st in &mut out {
            if cols
                .iter()
                .any(|c| c.key == st.key && c.label.trim().is_empty())
            {
                st.visible = true;
                st.pinned = false;
            }
        }
        if !out.iter().any(|c| c.visible) {
            if let Some(first) = out.first_mut() {
                first.visible = true;
            }
        }
        ColumnLayout {
            columns: out,
            percent: saved,
        }
    }

    fn find(&mut self, key: &str) -> Option<&mut ColState> {
        self.columns.iter_mut().find(|c| c.key == key)
    }

    /// Set a column's width, kept within the `limits` of the width it had when the change began: `from`, or the one set for it.
    pub fn resize(&mut self, key: &str, width: u32, min: u32, from: Option<u32>) {
        if let Some(c) = self.find(key) {
            let (least, most) = limits(min, from.or(c.width));
            c.width = Some(width.clamp(least, most));
        }
    }

    /// Forget a column's width so it is as wide as its content again (a pinned
    /// column keeps a fixed width).
    pub fn auto_width(&mut self, key: &str) {
        if let Some(c) = self.find(key).filter(|c| !c.pinned) {
            c.width = None;
        }
    }

    /// Show or hide a column. The last visible column stays.
    pub fn toggle_visible(&mut self, key: &str) {
        let visible = self.columns.iter().filter(|c| c.visible).count();
        if let Some(c) = self.find(key) {
            if !c.visible || visible > 1 {
                c.visible = !c.visible;
            }
        }
    }

    /// Pin or unpin a column. `now` is the width it has on the page: a column nobody sized keeps it from the pin on, as if a person
    /// had set it, so other rows never move a pinned column, and unpinning keeps it too (issue #1213). Without a width on the page
    /// (hidden, or a phone's card) it gets one later, from `keep_width`.
    pub fn toggle_pin(&mut self, key: &str, now: Option<u32>) {
        if let Some(c) = self.find(key) {
            c.pinned = !c.pinned;
        }
        self.keep_width(key, now);
    }

    /// Fix a pinned column that has no width yet at the width `now` it has on the page.
    pub fn keep_width(&mut self, key: &str, now: Option<u32>) {
        if let Some(c) = self.find(key).filter(|c| c.pinned) {
            c.width = c.width.or(now);
        }
    }

    /// Move a column one place left (`delta` -1) or right (1), past hidden columns.
    pub fn move_by(&mut self, key: &str, delta: i32) {
        let Some(from) = self.columns.iter().position(|c| c.key == key) else {
            return;
        };
        let step = if delta < 0 { -1 } else { 1 };
        let mut to = from as i32 + step;
        while to >= 0 && (to as usize) < self.columns.len() && !self.columns[to as usize].visible {
            to += step;
        }
        if to >= 0 && (to as usize) < self.columns.len() {
            self.columns.swap(from, to as usize);
        }
    }

    /// Drag `from` onto `target`: it takes the place of `target`.
    pub fn drop_on(&mut self, from: &str, target: &str) {
        let pos = |l: &ColumnLayout, k: &str| l.columns.iter().position(|c| c.key == k);
        let (Some(a), Some(b)) = (pos(self, from), pos(self, target)) else {
            return;
        };
        if a != b {
            let moved = self.columns.remove(a);
            self.columns.insert(b, moved);
        }
    }

    /// The visible columns (pinned first) and their grid, before the content was measured. `cols` are the
    /// page's columns, `selectable` adds the checkbox column. The tests read the layout through it.
    #[cfg(test)]
    pub fn view(&self, cols: &[Column], selectable: bool) -> View {
        self.view_fitting(cols, selectable, &Needs::default())
    }

    /// The same, with the width the content of each column needs (`needs`, measured once the rows show): a column nobody sized is
    /// as wide as its content, within its minimum and `MAX_WIDTH` (issue #248).
    pub fn view_fitting(&self, cols: &[Column], selectable: bool, needs: &Needs) -> View {
        let mut shown: Vec<(usize, &ColState)> = self
            .columns
            .iter()
            .filter(|s| s.visible)
            .filter_map(|s| cols.iter().position(|c| c.key == s.key).map(|i| (i, s)))
            .collect();
        shown.sort_by_key(|(_, s)| !s.pinned);
        let mut out: Vec<ViewCol> = shown
            .iter()
            .map(|(index, s)| {
                let col = &cols[*index];
                ViewCol {
                    index: *index,
                    key: col.key.clone(),
                    label: col.label.clone(),
                    sortable: col.sortable,
                    numeric: col.numeric,
                    pinned: s.pinned,
                    last_pinned: false,
                    hidden_on_phone: col.hidden_on_phone,
                    left: None,
                    phone_left: None,
                    phone_last_pinned: false,
                    width: s.width,
                }
            })
            .collect();
        pins::place(&mut out, if selectable { SELECT_WIDTH } else { 0 });
        grid(out, cols, selectable, needs)
    }
}

/// The minimum width of a column by key (used when resizing).
pub fn min_width_of(cols: &[Column], key: &str) -> u32 {
    min_of(cols, key)
}

#[cfg(test)]
#[path = "columns_tests.rs"]
mod tests;
