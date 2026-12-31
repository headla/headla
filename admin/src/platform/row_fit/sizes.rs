//! The sums behind the row fit (issues #947, #1302 and #1416): what the browser measured goes in, the height to set comes out. No page is needed
//! to test them.

/// The height, in pixels, of a header of `head` px and as many whole rows as fit a box `room` px high (never fewer than one row). The rows are
/// taken as drawn, in order: a row whose text wraps is taller than the others, so counting every row as the first one would end the box in the
/// middle of a row (issue #1416). `room` itself when there are no rows.
pub fn fitted_height(room: f64, head: f64, rows: &[f64]) -> f64 {
    let Some(first) = rows.first() else {
        return room;
    };
    let mut used = head + first;
    for row in &rows[1..] {
        if used + row > room + 0.001 {
            break;
        }
        used += row;
    }
    used
}

/// The smallest height of a card whose content (`content` px) does not fit its box (`shown` px high, `now` px as set): the card then stays as tall
/// as its content and the page scrolls (issue #1302). None when everything shows.
pub fn card_floor(now: f64, content: f64, shown: f64) -> Option<f64> {
    (content > shown + 1.0).then_some(now + (content - shown))
}

/// The smallest height of a page-filling list's scroll box (issue #1302): its heading and its first three rows, as drawn (a row whose text wraps
/// is taller than the others), and the scrollbar across the bottom, which takes room of its own. A list of fewer rows is as low as they are.
pub fn list_floor(head: f64, rows: &[f64], bar: f64) -> f64 {
    head + rows.iter().take(3).sum::<f64>() + bar
}

/// The floor of a scroll box from what it holds (issue #1416): its heading, the heights of its rows, and the height of the message of a list with
/// no rows, which counts as a row of its own. None when the box holds nothing to keep in view, so it gets no floor.
pub fn floor_for(head: f64, rows: &[f64], message: Option<f64>, bar: f64) -> Option<f64> {
    let mut shown = rows.iter().take(3).copied().collect::<Vec<_>>();
    shown.extend(message);
    (head > 0.0 || !shown.is_empty()).then(|| list_floor(head, &shown, bar))
}

#[cfg(test)]
mod tests {
    use super::{card_floor, fitted_height, floor_for, list_floor};

    #[test]
    fn a_list_with_no_rows_keeps_its_message() {
        // The message counts as a row: heading 40 + message 120, no scrollbar.
        assert_eq!(floor_for(40.0, &[], Some(120.0), 0.0), Some(160.0));
        // Without a heading (nothing narrows the list) the message alone is the floor.
        assert_eq!(floor_for(0.0, &[], Some(120.0), 0.0), Some(120.0));
        // A list with rows ignores no message and takes three rows at most.
        assert_eq!(floor_for(40.0, &[46.0; 5], None, 0.0), Some(178.0));
    }

    #[test]
    fn a_box_with_nothing_in_it_has_no_floor() {
        assert_eq!(floor_for(0.0, &[], None, 15.0), None);
        // A heading alone (a loading list before its bars) is a floor.
        assert_eq!(floor_for(40.0, &[], None, 0.0), Some(40.0));
    }

    #[test]
    fn a_squeezed_card_is_made_as_tall_as_its_content() {
        // 404 px high card whose content is 600 px but only 380 px shows: it needs 404 + 220.
        assert_eq!(card_floor(404.0, 600.0, 380.0), Some(624.0));
        assert_eq!(card_floor(404.0, 380.5, 380.0), None);
    }

    #[test]
    fn the_floor_is_the_heading_and_three_real_rows_and_the_bar() {
        // A wrapped row (80 px) counts as drawn; the fourth row does not count; the bar adds its own height.
        assert_eq!(list_floor(40.0, &[46.0, 80.0, 46.0, 46.0], 15.0), 227.0);
        // A list of two rows is as low as they are; none is the heading alone.
        assert_eq!(list_floor(40.0, &[46.0, 46.0], 0.0), 132.0);
        assert_eq!(list_floor(40.0, &[], 0.0), 40.0);
    }

    #[test]
    fn ends_on_a_whole_row() {
        // 40 px header, 46 px rows, 520 px of room: 10 rows (500 px) do not fit with the header, 10 * 46 + 40 = 500 does.
        let rows = [46.0; 20];
        assert_eq!(fitted_height(520.0, 40.0, &rows), 500.0);
        assert_eq!(fitted_height(546.0, 40.0, &rows), 546.0);
        assert_eq!(fitted_height(545.0, 40.0, &rows), 500.0);
    }

    #[test]
    fn a_tall_first_row_does_not_make_every_row_tall() {
        // The first row wraps to 120 px, the rest are 77 px: 40 + 120 + 77 * 4 = 468 fits 480, a fifth 77 px row (545) does not.
        let rows = [120.0, 77.0, 77.0, 77.0, 77.0, 77.0, 77.0];
        assert_eq!(fitted_height(480.0, 40.0, &rows), 468.0);
        // Rows that are all tall end where they would before.
        assert_eq!(fitted_height(480.0, 40.0, &[120.0; 6]), 400.0);
    }

    #[test]
    fn keeps_one_row_and_ignores_a_missing_row() {
        assert_eq!(fitted_height(60.0, 40.0, &[46.0; 3]), 86.0);
        assert_eq!(fitted_height(300.0, 40.0, &[]), 300.0);
    }
}
