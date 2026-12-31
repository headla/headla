//! The measured limits of the item form's button bar (issues #369, #707), kept apart from the browser steps that read the bar so they can be
//! tested without one: the bar ends just under its buttons, the buttons start at the title's edge, and they come in the agreed order.

/// The most the toolbar may reach under its lowest shown button: its 10 px padding and its border, with a little to spare (issue #369:
/// the hidden "Discard changes" once kept a line of its own on a phone, an empty band of about 65 px).
const MOST_UNDER: f64 = 14.0;

/// The toolbar ends just under its buttons: `band` is the distance from the lowest shown button to the bottom of the bar.
pub(super) fn ends_under_buttons(at: &str, band: f64) -> Result<(), String> {
    if band > MOST_UNDER {
        return Err(format!("{at}: the bar has an empty band of {band:.0}px under its buttons"));
    }
    Ok(())
}

/// On a wide window the buttons end at the right edge of the bar (issues #442, #979): `gap_right` is the free room after the last one.
pub(super) fn ends_at_edge(at: &str, gap_right: i64) -> Result<(), String> {
    if gap_right.abs() > 2 {
        return Err(format!("{at}: the last button ends {gap_right}px from the right edge of the bar (the row must sit at the right edge)"));
    }
    Ok(())
}

/// Where the row of buttons stands from 601 px up (issues #979, #1023): beside the title it ends at the right edge of the bar; under it, in a row
/// of its own, it starts at the head's left edge, where a new item's row starts too. The gaps are the free room before and after the buttons.
pub(super) fn row_place(at: &str, under: bool, gap_left: i64, gap_right: i64) -> Result<(), String> {
    if !under {
        return ends_at_edge(at, gap_right);
    }
    if gap_left.abs() > 2 {
        return Err(format!("{at}: the row of buttons under the title starts {gap_left}px from the left edge of the bar"));
    }
    Ok(())
}

/// Discard changes, Delete, Save and its menu half are one height and sit on one centre line (issue #442); `heights` holds (height, centre)
/// for each of them, in that order.
pub(super) fn one_height(at: &str, heights: &[Option<(f64, i64)>]) -> Result<(), String> {
    let Some(Some((h, c))) = heights.first() else { return Err(format!("{at}: Discard changes is missing")) };
    if let Some(odd) = heights.iter().flatten().find(|(oh, oc)| (oh - h).abs() > 0.5 || (oc - c).abs() > 1) {
        return Err(format!("{at}: the buttons differ in height or centre line: {heights:?} ({odd:?} against {h} high at {c})"));
    }
    Ok(())
}

/// The idle Discard changes stays readable (WCAG 1.4.3: 4.5 to 1 for its words), and the sticky
/// head is no taller than `most` px (issue #442).
pub(super) fn readable_and_compact(at: &str, contrast: f64, height: i64, most: i64) -> Result<(), String> {
    if contrast < 4.5 {
        return Err(format!("{at}: Discard changes has a contrast of {contrast} to 1, under 4.5 (it looks disabled)"));
    }
    if height > most {
        return Err(format!("{at}: the sticky head is {height}px high, over {most}px"));
    }
    Ok(())
}

/// The row of buttons of a new item and of a saved item starts at one edge (issue #979): `a` and `b` are the two pages' edges in pixels.
pub(super) fn same_edge(at: &str, a: f64, b: f64) -> Result<(), String> {
    if (a - b).abs() > 1.5 {
        return Err(format!("{at}: the row of buttons of a new item has an edge at {a:.0}px, a saved item's at {b:.0}px"));
    }
    Ok(())
}

/// The first change moves nothing in the head (issue #363, #979): `before` and `after` are the bar's height, the title's top and the chip's width.
pub(super) fn nothing_moved(at: &str, before: [f64; 3], after: [f64; 3]) -> Result<(), String> {
    // The chip's width is not compared: it hugs its words and may grow with them (issue #269 review); what it must not do is push the title or
    // the bar, which the height and the title's top show.
    if before.iter().zip(after).take(2).any(|(b, a)| (b - a).abs() > 1.0) {
        return Err(format!("{at}: the first change moved the head (height, title top, chip width) from {before:?} to {after:?}"));
    }
    Ok(())
}

/// Where the state chip stands (issue #979). `c` is the chip's top, bottom and left, then the title's top, bottom, left and right, and its
/// lines, the least width the chip's place asks for and the width of the row they share. A title of one line has the chip beside it, level with it, when both fit
/// in the row; a longer title may have the chip under it, at its left edge.
pub(super) fn chip_place(at: &str, c: [f64; 10]) -> Result<(), String> {
    let [top, bottom, left, t_top, t_bottom, t_left, t_right, lines, chip_w, row_w] = c;
    let fits = (t_right - t_left) + 8.0 + chip_w <= row_w;
    let beside = left >= t_right - 0.5 && ((top + bottom) - (t_top + t_bottom)).abs() <= 12.0;
    let under = top >= t_bottom - 1.0 && (left - t_left).abs() <= 1.0;
    if lines <= 1.0 && fits && !beside {
        return Err(format!("{at}: the title is one line and the state chip is not beside it (chip {top:.0}-{bottom:.0} at {left:.0}, title {t_top:.0}-{t_bottom:.0} to {t_right:.0})"));
    }
    // The chip hugs its words: a chip stretched over most of its row reads as a bar (the #269 review: 290 px at 390 px).
    if chip_w > row_w * 0.75 {
        return Err(format!("{at}: the state chip is {chip_w:.0} px wide in a row of {row_w:.0}: it should fit its words"));
    }
    if !beside && !under {
        return Err(format!("{at}: the state chip is neither beside the title nor under it at its left edge (chip {top:.0}-{bottom:.0} at {left:.0}, title {t_top:.0}-{t_bottom:.0} from {t_left:.0})"));
    }
    Ok(())
}

/// The keyboard goes through the buttons in the order they stand on the screen (WCAG 2.4.3, issue #707): `dom` is the order of the page,
/// `row` the order drawn, left to right.
pub(super) fn tab_follows_screen(at: &str, dom: &[String], row: &[String]) -> Result<(), String> {
    if dom != row {
        return Err(format!("{at}: the keyboard order {dom:?} is not the order on the screen {row:?}"));
    }
    Ok(())
}

/// Discard changes reads as what it does at every width (a word, not only an undo arrow like a view switch) and stands in the same place at
/// every width: first, before Delete and Save, with the panel toggle last (issue #369, first screenshot review; issue #707: one order on a
/// phone and on a wide window).
pub(super) fn discard_with_form_actions(at: &str, text: &str, row: &[String]) -> Result<(), String> {
    if !text.chars().any(char::is_alphabetic) {
        return Err(format!("{at}: Discard changes has no visible label"));
    }
    if let Some(wrapped) = row.iter().find(|r| r.starts_with("next line: ")) {
        return Err(format!("{at}: the buttons take two lines ({wrapped}): {row:?}"));
    }
    let place = |id: &str| row.iter().position(|r| r == id);
    let order = [place("discard-changes"), place("delete-item"), place("save")];
    let toggle_last = place("toggle-aside").is_none_or(|p| p + 1 == row.len());
    if order.iter().any(Option::is_none) || !order.is_sorted() || !toggle_last {
        return Err(format!("{at}: the buttons are in the order {row:?}, not Discard, Delete, Save and the panel toggle last"));
    }
    Ok(())
}

// The closest tests are the self-test steps `item-header` and `form-changes`, which measure a real bar in the browser; these pin the
// limit itself without a browser, so they live here beside it.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_with_an_empty_band_under_its_buttons_is_a_fault() {
        let err = ends_under_buttons("at 390x844, saved", 65.0).unwrap_err();
        assert!(err.contains("65px"), "{err}");
    }

    #[test]
    fn a_bar_that_ends_under_its_padding_passes() {
        assert_eq!(ends_under_buttons("at 390x844, saved", 11.0), Ok(()));
    }

    fn ids(row: &[&str]) -> Vec<String> {
        row.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn an_icon_only_discard_after_the_panel_toggle_is_a_fault() {
        let row = ids(&["delete-item", "save", "toggle-aside", "discard-changes"]);
        assert!(discard_with_form_actions("at 1440x900", "", &row).unwrap_err().contains("no visible label"));
        assert!(discard_with_form_actions("at 1440x900", "Discard", &row).unwrap_err().contains("order"));
        assert!(discard_with_form_actions("at 390x844", "Discard", &row).unwrap_err().contains("order"));
    }

    #[test]
    fn a_panel_toggle_on_a_line_of_its_own_is_a_fault() {
        let row = ids(&["discard-changes", "delete-item", "save", "next line: toggle-aside"]);
        assert!(discard_with_form_actions("at 390x844", "Discard", &row).unwrap_err().contains("two lines"));
    }

    #[test]
    fn a_labelled_discard_before_delete_with_the_toggle_last_passes_at_every_width() {
        let row = ids(&["discard-changes", "delete-item", "save", "toggle-aside"]);
        assert_eq!(discard_with_form_actions("at 1440x900", "Discard changes", &row), Ok(()));
        assert_eq!(discard_with_form_actions("at 390x844", "Discard", &row), Ok(()));
    }

    // Closest: `a_labelled_discard_before_delete_with_the_toggle_last_passes_at_every_width` tests the drawn order; this one the keyboard order.
    #[test]
    fn a_keyboard_order_that_differs_from_the_screen_is_a_fault() {
        let screen = ids(&["delete-item", "save", "toggle-aside", "discard-changes"]);
        let dom = ids(&["discard-changes", "delete-item", "save", "toggle-aside"]);
        assert!(tab_follows_screen("at 390x844", &dom, &screen).unwrap_err().contains("keyboard order"));
        assert_eq!(tab_follows_screen("at 390x844", &screen, &screen), Ok(()));
    }

    // Closest: `a_bar_with_an_empty_band_under_its_buttons_is_a_fault` tests the other limit (vertical); this one is the horizontal limit.
    #[test]
    fn buttons_away_from_the_right_edge_are_a_fault() {
        assert!(ends_at_edge("at 390x844", 190).unwrap_err().contains("190px"));
        assert_eq!(ends_at_edge("at 390x844", 0), Ok(()));
        assert!(row_place("at 1440x900", false, 700, 190).unwrap_err().contains("190px from the right"));
        assert!(row_place("at 1024x768", true, 58, 0).unwrap_err().contains("58px from the left"));
        assert_eq!(row_place("at 1440x900", false, 700, 0), Ok(()));
        assert_eq!(row_place("at 1024x768", true, 0, 365), Ok(()));
    }

    // Closest: `a_labelled_discard_before_delete_with_the_toggle_last_passes_at_every_width` (the order); this one the heights of the same buttons.
    #[test]
    fn a_shorter_discard_is_a_fault() {
        let same = [Some((36.0, 100)), Some((36.0, 100)), Some((36.0, 100)), Some((36.0, 100))];
        assert_eq!(one_height("at 1440x900", &same), Ok(()));
        let short = [Some((33.0, 100)), Some((36.0, 100)), Some((36.0, 100)), Some((36.0, 100))];
        assert!(one_height("at 390x844", &short).unwrap_err().contains("differ"));
        assert!(one_height("at 390x844", &[None, Some((36.0, 100))]).unwrap_err().contains("missing"));
    }

    // Closest: `a_bar_with_an_empty_band_under_its_buttons_is_a_fault` (the head's size); this one adds the contrast.
    #[test]
    fn a_washed_out_discard_or_a_tall_head_is_a_fault() {
        assert!(readable_and_compact("at 390x844", 2.1, 120, 150).unwrap_err().contains("contrast"));
        assert!(readable_and_compact("at 390x844", 7.0, 360, 150).unwrap_err().contains("360px"));
        assert_eq!(readable_and_compact("at 390x844", 7.0, 120, 150), Ok(()));
    }

    // Closest: `buttons_starting_away_from_the_title_edge_are_a_fault` tests one page against its title; these compare two pages and place the chip.
    #[test]
    fn rows_of_two_pages_with_different_edges_are_a_fault() {
        assert!(same_edge("at 390x844", 74.0, 16.0).unwrap_err().contains("edge at 74px"));
        assert_eq!(same_edge("at 390x844", 16.0, 16.4), Ok(()));
    }

    #[test]
    fn a_head_that_moves_at_the_first_change_is_a_fault() {
        assert!(nothing_moved("at 390x844", [70.0, 20.0, 112.0], [96.0, 20.0, 112.0]).unwrap_err().contains("moved"));
        // A chip that hugs its words may grow without moving anything else.
        assert_eq!(nothing_moved("at 390x844", [70.0, 20.0, 112.0], [70.0, 20.0, 150.0]), Ok(()));
        assert_eq!(nothing_moved("at 390x844", [70.0, 20.0, 160.0], [70.0, 20.0, 160.0]), Ok(()));
    }

    #[test]
    fn a_chip_under_a_title_of_one_line_is_a_fault() {
        // chip below the title, at its left edge, title one line
        let under = [60.0, 82.0, 74.0, 30.0, 54.0, 74.0, 200.0, 1.0, 144.0, 300.0];
        assert!(chip_place("at 390x844", under).unwrap_err().contains("not beside"));
        let beside = [30.0, 52.0, 210.0, 30.0, 54.0, 74.0, 200.0, 1.0, 144.0, 300.0];
        assert_eq!(chip_place("at 390x844", beside), Ok(()));
        // A title of one line too wide to share the row with the chip has it under, at its left edge.
        let wide = [60.0, 82.0, 74.0, 30.0, 54.0, 74.0, 238.0, 1.0, 144.0, 300.0];
        assert_eq!(chip_place("at 390x844", wide), Ok(()));
        let long_under = [90.0, 112.0, 74.0, 30.0, 84.0, 74.0, 300.0, 3.0, 144.0, 300.0];
        assert_eq!(chip_place("at 390x844", long_under), Ok(()));
        let astray = [90.0, 112.0, 120.0, 30.0, 84.0, 74.0, 300.0, 3.0, 144.0, 300.0];
        assert!(chip_place("at 390x844", astray).unwrap_err().contains("neither"));
    }
}
