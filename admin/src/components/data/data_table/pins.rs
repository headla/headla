//! Where the pinned columns of a list sit: each one's distance from the start of the row, on a wide window and on a phone, and which one is
//! the last (it draws the shadow). A phone does not draw the columns that are not on a phone, so they take no room there (issue #380). Pure
//! logic, so it is unit-tested. And the width a pinned column keeps, read from the page when its pin is pressed or, when its heading is not
//! drawn then, once it is (issue #1213).

use super::columns::{ColumnLayout, ViewCol};
use super::resize::header_id;
use super::table_state::Table;
use super::types::Column;
use dioxus::prelude::ReadableExt;

/// The width the column `key` has on the page now, read once when its pin is pressed.
pub(super) fn width_now(table: Table, key: &str) -> Option<u32> {
    let id = header_id(&table.list.peek(), key);
    drawn(crate::platform::measure::width_of(&id))
}

/// The pinned columns on the page that have no width yet: pinned while hidden or from a phone's card, or saved before a pin kept one.
pub(super) fn without_width(layout: &ColumnLayout) -> Vec<String> {
    let waits = layout
        .columns
        .iter()
        .filter(|c| c.visible && c.pinned && c.width.is_none());
    waits.map(|c| c.key.clone()).collect()
}

/// Give the pinned columns `keys` the width their headings have now, those that are drawn. Call it once the grid has the widths of its
/// content. The layout is changed through `columns`, so its saved widths are for the text size the heading was measured at (issue #1321).
pub(super) fn keep_widths(table: Table, columns: &[Column], keys: &[String]) {
    let read = keys.iter().map(|k| (k, width_now(table, k)));
    let drawn: Vec<_> = read.filter(|(_, w)| w.is_some()).collect();
    if drawn.is_empty() {
        return;
    }
    table.change(columns, |l| {
        for (key, width) in drawn {
            l.keep_width(key, width);
        }
    });
}

impl ColumnLayout {
    /// The pinned column `key` forgets its width, so `keep_widths` gives it the one its heading has once that is drawn. A phone's card has
    /// no heading to measure, so Reset width there cannot fit the column (issue #1321).
    pub(super) fn forget_width(&mut self, key: &str) {
        let pinned = self.columns.iter_mut().find(|c| c.key == key && c.pinned);
        if let Some(c) = pinned {
            c.width = None;
        }
    }
}

/// A width read from a heading, in whole pixels. None when the heading is not drawn: a stacked card on a phone hides it (no width) or
/// leaves one pixel of it for screen readers.
fn drawn(read: Option<f64>) -> Option<u32> {
    read.filter(|w| *w > 1.0).map(|w| w.round() as u32)
}

/// Set `left`, `phone_left`, `last_pinned` and `phone_last_pinned` of the pinned columns, which come first in `cols`; `start` is the width of
/// the checkbox column before them (0 without one).
pub(super) fn place(cols: &mut [ViewCol], start: u32) {
    let (mut left, mut phone_left) = (start, start);
    for c in cols.iter_mut() {
        c.left = None;
        c.phone_left = None;
        c.last_pinned = false;
        c.phone_last_pinned = false;
        if !c.pinned {
            continue;
        }
        c.left = Some(left);
        left += c.width.unwrap_or(0);
        if !c.hidden_on_phone {
            c.phone_left = Some(phone_left);
            phone_left += c.width.unwrap_or(0);
        }
    }
    if let Some(last) = cols.iter_mut().rfind(|c| c.pinned) {
        last.last_pinned = true;
    }
    if let Some(last) = cols.iter_mut().rfind(|c| c.pinned && !c.hidden_on_phone) {
        last.phone_last_pinned = true;
    }
}

// The closest test, `pinned_columns_come_first_with_offsets_and_fixed_widths` in columns_tests.rs, cannot take these lines: that file is at the
// 300-line limit. A phone's offsets are this module's own behaviour (issue #380).
#[cfg(test)]
mod tests {
    use super::super::columns::ColumnLayout;
    use super::super::header::{cell_class, pin_style};
    use super::super::types::Column;

    fn cols() -> Vec<Column> {
        super::super::tracks::tests::phone_cols()
    }

    #[test]
    fn a_pinned_column_that_is_not_on_a_phone_takes_no_room_there() {
        let mut l = ColumnLayout::from_defaults(&cols());
        l.toggle_pin("views", Some(160));
        l.toggle_pin("status", Some(160));
        l.drop_on("views", "status");
        let v = l.view(&cols(), true);
        let keys: Vec<&str> = v.cols.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(keys, ["views", "status", "title"]);
        let at = |f: fn(&super::ViewCol) -> Option<u32>| v.cols.iter().map(f).collect::<Vec<_>>();
        assert_eq!(at(|c| c.left), [Some(44), Some(204), None]);
        assert_eq!(
            at(|c| c.phone_left),
            [None, Some(44), None],
            "on a phone the status starts after the checkbox"
        );
        assert_eq!(pin_style(&v.cols[1]), "--pin:204px;--pin-phone:44px");
        assert_eq!(
            pin_style(&v.cols[0]),
            "--pin:44px",
            "a column a phone does not draw has no place there"
        );
        assert_eq!(pin_style(&v.cols[2]), "");
        assert!(cell_class(&v.cols[1]).contains("pinned-last-phone"));
    }

    /// The heading of a stacked card is one pixel wide or not drawn at all: that is not the column's width.
    #[test]
    fn only_a_heading_that_is_drawn_has_a_width_to_keep() {
        assert_eq!(super::drawn(Some(212.6)), Some(213));
        assert_eq!(super::drawn(Some(1.0)), None);
        assert_eq!(super::drawn(Some(0.0)), None);
        assert_eq!(super::drawn(None), None);
    }

    /// Closest: `pin_keeps_width` in columns_tests.rs, whose columns are drawn when they are pinned.
    #[test]
    fn a_pin_without_a_width_waits_for_its_heading_and_keeps_the_first_one() {
        let saved = r#"{"columns":[{"key":"title","pinned":true},{"key":"status","pinned":true,"width":90},{"key":"views","pinned":true,"visible":false}]}"#;
        let l: ColumnLayout = serde_json::from_str(saved).unwrap_or_default();
        let mut l = l.reconcile(&cols());
        assert_eq!(super::without_width(&l), ["title"], "views is hidden");
        l.toggle_visible("views");
        assert_eq!(super::without_width(&l), ["title", "views"]);
        l.keep_width("title", None);
        assert_eq!(l.columns[0].width, None, "its heading is not drawn yet");
        for width in [263, 400] {
            l.keep_width("title", Some(width));
            l.keep_width("status", Some(width));
        }
        assert_eq!(super::without_width(&l), ["views"]);
        assert_eq!(l.view(&cols(), true).cols[1].left, Some(44 + 263));
        l.toggle_pin("views", None);
        l.keep_width("views", Some(120));
        let widths: Vec<_> = l.columns.iter().map(|c| c.width).collect();
        assert_eq!(widths, [Some(263), Some(90), None], "views is not pinned");
    }

    /// Closest: `a_pin_without_a_width_waits_for_its_heading_and_keeps_the_first_one` above, which keeps the width; this one is the same width
    /// at another text size (issue #1321: a column pinned at 100 % cut its text at 130 %).
    #[test]
    fn a_kept_width_grows_with_the_text_size_and_comes_back_with_it() {
        let at = |p: u32| -> Vec<Column> { cols().into_iter().map(|c| c.at(p)).collect() };
        let width = |l: &ColumnLayout, p: u32, i: usize| l.view(&at(p), false).cols[i].width;
        let mut l = ColumnLayout::from_defaults(&at(100));
        l.toggle_pin("title", Some(200));
        l.resize("status", 100, 60, None);
        let saved = serde_json::to_string(&l).unwrap_or_default();
        assert!(
            !saved.contains("percent"),
            "at the default size nothing new is saved: {saved}"
        );
        let big = l.clone().reconcile(&at(130));
        assert_eq!(
            (width(&big, 130, 0), width(&big, 130, 1)),
            (Some(260), Some(130))
        );
        assert_eq!(
            big.reconcile(&at(100)).columns[0].width,
            Some(200),
            "back at the default size"
        );
        let old: ColumnLayout = serde_json::from_str(&saved).unwrap_or_default();
        assert_eq!(
            old.reconcile(&at(130)).columns[0].width,
            Some(260),
            "saved before: it is for 100 %"
        );
        let mut kept = ColumnLayout::from_defaults(&at(130)).reconcile(&at(130));
        kept.toggle_pin("title", Some(260));
        let again = kept.clone().reconcile(&at(130));
        assert_eq!(
            again.columns[0].width,
            Some(260),
            "a width kept at 130 % stays at 130 %"
        );
        assert_eq!(kept.reconcile(&at(100)).columns[0].width, Some(200));
    }

    /// Closest: `a_kept_width_grows_with_the_text_size_and_comes_back_with_it` above, whose 260 divides exactly; 258 does not, and this one
    /// goes through the unscaled columns `use_table` reads a saved layout with, as a reload does.
    #[test]
    fn a_width_kept_at_130_percent_is_not_changed_by_a_reload() {
        let at = |p: u32| -> Vec<Column> { cols().into_iter().map(|c| c.at(p)).collect() };
        let mut l = ColumnLayout::from_defaults(&at(130));
        l.toggle_pin("title", Some(258));
        let saved = serde_json::to_string(&l).unwrap_or_default();
        let loaded: ColumnLayout = serde_json::from_str(&saved).unwrap_or_default();
        let loaded = loaded.fit(&at(100));
        assert_eq!(
            loaded.columns[0].width,
            Some(258),
            "read before the size is known"
        );
        let drawn = loaded.reconcile(&at(130));
        assert_eq!(drawn.columns[0].width, Some(258), "the same width at 130 %");
    }

    /// Closest: `a_pin_without_a_width_waits_for_its_heading_and_keeps_the_first_one` above, which waits for a heading; this one is the
    /// Reset width of a pinned column whose heading a phone's card does not draw.
    #[test]
    fn reset_width_on_a_phone_forgets_the_width_until_the_heading_is_drawn() {
        let mut l = ColumnLayout::from_defaults(&cols());
        l.toggle_pin("title", Some(300));
        l.resize("status", 90, 60, None);
        assert_eq!(super::drawn(Some(1.0)), None, "a phone's card");
        l.forget_width("title");
        l.forget_width("status");
        assert_eq!(l.columns[0].width, None);
        assert_eq!(super::without_width(&l), ["title"], "kept once drawn");
        assert_eq!(l.columns[1].width, Some(90), "an unpinned width stays");
        l.keep_width("title", Some(240));
        assert_eq!(l.columns[0].width, Some(240));
    }

    #[test]
    fn the_last_pinned_column_on_a_phone_draws_the_shadow_there() {
        let mut l = ColumnLayout::from_defaults(&cols());
        l.toggle_pin("status", Some(160));
        l.toggle_pin("views", Some(160));
        let v = l.view(&cols(), false);
        let last: Vec<(bool, bool)> = v
            .cols
            .iter()
            .map(|c| (c.last_pinned, c.phone_last_pinned))
            .collect();
        assert_eq!(last, [(false, true), (true, false), (false, false)]);
        assert_eq!(v.cols[0].phone_left, Some(0));
        assert!(!cell_class(&v.cols[1]).contains("pinned-last-phone"));
    }
}
