//! Row selection: which row ids are ticked, and the state of the header checkbox.

use std::collections::BTreeSet;

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Selection {
    ids: BTreeSet<String>,
    /// The row ticked last: a Shift-click selects every row from it to the one clicked.
    anchor: Option<String>,
    /// Rows that cannot be selected (a page may close some: the people whose account the viewer may not change, issue #1113). Nothing
    /// selects them: not a click, a range, the header box or "all".
    closed: BTreeSet<String>,
}

/// The header checkbox: none, some or all of the rows on the page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tick {
    None,
    Some,
    All,
}

impl Selection {
    pub fn contains(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The selected ids, in order.
    pub fn ids(&self) -> Vec<String> {
        self.ids.iter().cloned().collect()
    }

    /// Close exactly these rows to selection; one that was ticked is let go.
    pub fn close(&mut self, ids: &[String]) {
        self.closed = ids.iter().cloned().collect();
        self.ids.retain(|id| !self.closed.contains(id));
    }

    /// Whether `id` cannot be selected.
    pub fn is_closed(&self, id: &str) -> bool {
        self.closed.contains(id)
    }

    pub fn toggle(&mut self, id: &str) {
        if self.closed.contains(id) {
            return;
        }
        if !self.ids.remove(id) {
            self.ids.insert(id.to_string());
        }
        self.anchor = Some(id.to_string());
    }

    /// A Shift-click on `id`: every row of the page from the one ticked last to this one is selected. With no row ticked before (or one that is
    /// not on this page) it is an ordinary click.
    pub fn toggle_range(&mut self, page: &[String], id: &str) {
        let from = self
            .anchor
            .as_ref()
            .and_then(|a| page.iter().position(|p| p == a));
        let to = page.iter().position(|p| p == id);
        let (Some(from), Some(to)) = (from, to) else {
            return self.toggle(id);
        };
        let (low, high) = (from.min(to), from.max(to));
        let open = page[low..=high]
            .iter()
            .filter(|id| !self.closed.contains(*id));
        self.ids.extend(open.cloned());
        self.anchor = Some(id.to_string());
    }

    /// Select exactly these rows (all the rows that match, not only the page).
    pub fn set_all(&mut self, ids: Vec<String>) {
        self.ids = ids
            .into_iter()
            .filter(|id| !self.closed.contains(id))
            .collect();
    }

    pub fn clear(&mut self) {
        self.ids.clear();
        self.anchor = None;
    }

    /// The header checkbox for the rows on this page.
    pub fn tick(&self, page: &[String]) -> Tick {
        let open = page.iter().filter(|id| !self.closed.contains(*id));
        let (chosen, all) = (
            open.clone().filter(|id| self.contains(id)).count(),
            open.count(),
        );
        match chosen {
            0 => Tick::None,
            n if n == all => Tick::All,
            _ => Tick::Some,
        }
    }

    /// Click on the header checkbox: select the whole page, or, when it is
    /// all selected already, none of it.
    pub fn toggle_page(&mut self, page: &[String]) {
        if self.tick(page) == Tick::All {
            page.iter().for_each(|id| {
                self.ids.remove(id);
            });
        } else {
            let open = page.iter().filter(|id| !self.closed.contains(*id));
            self.ids.extend(open.cloned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn rows_toggle_on_and_off() {
        let mut s = Selection::default();
        assert!(s.is_empty());
        s.toggle("a");
        s.toggle("b");
        assert_eq!((s.len(), s.contains("a")), (2, true));
        s.toggle("a");
        assert_eq!((s.ids(), s.contains("a")), (ids(&["b"]), false));
        s.clear();
        assert!(s.is_empty());
    }

    #[test]
    fn the_header_checkbox_shows_none_some_or_all() {
        let page = ids(&["1", "2", "3"]);
        let mut s = Selection::default();
        assert_eq!(s.tick(&page), Tick::None);
        s.toggle("2");
        assert_eq!(s.tick(&page), Tick::Some);
        s.toggle_page(&page);
        assert_eq!(
            s.tick(&page),
            Tick::All,
            "some selected: the click selects the rest"
        );
        s.toggle_page(&page);
        assert_eq!(
            s.tick(&page),
            Tick::None,
            "all selected: the click clears the page"
        );
    }

    #[test]
    fn selections_on_other_pages_are_kept() {
        let mut s = Selection::default();
        s.toggle("9");
        let page = ids(&["1", "2"]);
        s.toggle_page(&page);
        s.toggle_page(&page);
        assert_eq!(s.ids(), ids(&["9"]));
        assert_eq!(
            s.tick(&[]),
            Tick::None,
            "an empty page has nothing to select"
        );
    }

    #[test]
    fn a_shift_click_selects_the_rows_between_the_last_click_and_this_one() {
        let page = ids(&["1", "2", "3", "4", "5"]);
        let mut s = Selection::default();
        s.toggle("2");
        s.toggle_range(&page, "4");
        assert_eq!(s.ids(), ids(&["2", "3", "4"]));
        // The range runs either way, and the new end is the next start.
        s.toggle_range(&page, "1");
        assert_eq!(s.ids(), ids(&["1", "2", "3", "4"]));
        s.toggle_range(&page, "5");
        assert_eq!(s.ids(), ids(&["1", "2", "3", "4", "5"]));
    }

    #[test]
    fn a_shift_click_with_no_start_on_the_page_is_an_ordinary_click() {
        let page = ids(&["1", "2", "3"]);
        let mut s = Selection::default();
        s.toggle_range(&page, "2");
        assert_eq!(s.ids(), ids(&["2"]));
        let mut other_page = Selection::default();
        other_page.toggle("99");
        other_page.toggle_range(&page, "3");
        assert_eq!(
            other_page.ids(),
            ids(&["3", "99"]),
            "99 was on another page: only 3 is added"
        );
        s.clear();
        s.toggle_range(&page, "1");
        assert_eq!(s.ids(), ids(&["1"]), "clearing forgets the start");
    }

    #[test]
    fn all_the_rows_that_match_can_be_selected_at_once() {
        let mut s = Selection::default();
        s.toggle("1");
        s.set_all(ids(&["1", "2", "3", "4"]));
        assert_eq!(s.len(), 4);
        s.toggle("3");
        assert_eq!(s.ids(), ids(&["1", "2", "4"]));
    }

    // The closest test is `all_the_rows_that_match_can_be_selected_at_once`; it cannot be extended, because it never closes a row.
    #[test]
    fn a_closed_row_is_never_selected() {
        let page = ids(&["1", "2", "3", "4"]);
        let mut s = Selection::default();
        s.toggle("2");
        s.close(&ids(&["2", "3"]));
        assert!(s.is_empty(), "closing lets a ticked row go");
        assert!(s.is_closed("3") && !s.is_closed("1"));
        s.toggle("3");
        assert!(s.is_empty(), "a click on a closed row ticks nothing");
        s.toggle_page(&page);
        assert_eq!(s.ids(), ids(&["1", "4"]), "the header box leaves it out");
        assert_eq!(
            s.tick(&page),
            Tick::All,
            "and counts only the rows that can be selected"
        );
        s.clear();
        s.toggle("1");
        s.toggle_range(&page, "4");
        assert_eq!(s.ids(), ids(&["1", "4"]), "a range skips it");
        s.set_all(ids(&["1", "2", "3", "4"]));
        assert_eq!(s.ids(), ids(&["1", "4"]), "so does select all");
        s.close(&[]);
        s.toggle("2");
        assert_eq!(
            s.ids(),
            ids(&["1", "2", "4"]),
            "an open row is selected again"
        );
    }
}
