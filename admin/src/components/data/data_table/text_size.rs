//! The text size the widths of a saved layout are for (issue #1321). A width in pixels that was right at the default size cuts the words of
//! the column when the person's text is larger, so the layout keeps the size its widths are for and `reconcile` scales them to the size
//! the columns are asked at. At the default size nothing is saved, so layouts saved before stay as they are.

use super::columns::ColumnLayout;
use super::types::Column;

/// Is this the stored size of the default text (0)? Such a size is not saved.
pub(super) fn is_default(percent: &u32) -> bool {
    *percent == 0
}

/// The size to store for `percent` of the default: 0 for the default itself.
pub(super) fn stored(percent: u32) -> u32 {
    if percent == 100 {
        0
    } else {
        percent
    }
}

impl ColumnLayout {
    /// [`ColumnLayout::fit`], then the widths scaled to the text size of `cols`.
    pub fn reconcile(self, cols: &[Column]) -> ColumnLayout {
        self.fit(cols).scaled(cols)
    }

    /// The layout with its widths scaled to the text size of `cols`: only when the page draws, where that size is known. A saved layout
    /// is never scaled and stored before then, because a rounded width does not come back (258 at 130 % is 198 at 100 %, then 257).
    pub(super) fn scaled(mut self, cols: &[Column]) -> ColumnLayout {
        let now = cols.first().map_or(100, |c| c.percent);
        let was = if self.percent == 0 { 100 } else { self.percent };
        if was != now {
            for c in self.columns.iter_mut() {
                c.width = c.width.map(|w| (w * now + was / 2) / was);
            }
        }
        self.percent = stored(now);
        self
    }
}
