//! Sorting for lists the API hands over whole (data model, policies, members):
//! the same rules the API applies to its own lists, shared from the core crate.

use headla_core::{sort_by_keys, SortKey};

/// Sort `rows` of any shape by the table's `sort` parameter, with `key` giving the sort key of a row for a column.
///
/// Only the positions of the rows are sorted, so the sort itself (a large piece of code) is made once and not for each shape of row.
pub fn sort_rows<T>(
    rows: &mut [T],
    sort: Option<String>,
    allowed: &[&str],
    key: impl Fn(&T, &str) -> SortKey,
) {
    let keys: Vec<String> = sort
        .iter()
        .flat_map(|s| s.split(','))
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let mut order: Vec<usize> = (0..rows.len()).collect();
    let of_position: &dyn Fn(&usize, &str) -> SortKey = &|i, column| key(&rows[*i], column);
    if sort_by_keys(&mut order, &keys, allowed, of_position).is_ok() {
        arrange(rows, &order);
    }
}

/// Put the rows in the order given: the row now at `order[0]` goes first, and so on.
fn arrange<T>(rows: &mut [T], order: &[usize]) {
    // `at[original]` is where the row that was `original` is now; `was[place]` is which original row is at `place`.
    let mut at: Vec<usize> = (0..rows.len()).collect();
    let mut was = at.clone();
    for (place, &original) in order.iter().enumerate() {
        let now = at[original];
        rows.swap(place, now);
        let displaced = was[place];
        was[now] = displaced;
        at[displaced] = now;
        was[place] = original;
        at[original] = place;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Row {
        name: Option<&'static str>,
        n: u32,
    }

    fn key(r: &Row, column: &str) -> SortKey {
        match column {
            "n" => SortKey::Num(f64::from(r.n)),
            _ => SortKey::opt_text(r.name),
        }
    }

    fn rows(list: &[(Option<&'static str>, u32)]) -> Vec<Row> {
        list.iter()
            .map(|(name, n)| Row { name: *name, n: *n })
            .collect()
    }

    fn names(rows: &[Row]) -> Vec<Option<&'static str>> {
        rows.iter().map(|r| r.name).collect()
    }

    #[test]
    fn sorts_text_without_case_and_numbers_by_value() {
        let mut list = rows(&[(Some("b"), 10), (Some("A"), 9), (Some("c"), 100)]);
        sort_rows(&mut list, Some("name".into()), &["name", "n"], key);
        assert_eq!(names(&list), [Some("A"), Some("b"), Some("c")]);
        sort_rows(&mut list, Some("-n".into()), &["name", "n"], key);
        assert_eq!(names(&list), [Some("c"), Some("b"), Some("A")]);
    }

    #[test]
    fn rows_are_put_in_any_order_that_is_asked_for() {
        for order in [vec![2, 0, 1], vec![1, 2, 0], vec![0, 1, 2], vec![2, 1, 0]] {
            let mut rows = vec!["a", "b", "c"];
            arrange(&mut rows, &order);
            let expected: Vec<&str> = order.iter().map(|i| ["a", "b", "c"][*i]).collect();
            assert_eq!(rows, expected, "{order:?}");
        }
        let mut five = vec![10, 11, 12, 13, 14];
        arrange(&mut five, &[3, 1, 4, 0, 2]);
        assert_eq!(five, [13, 11, 14, 10, 12]);
    }

    #[test]
    fn unknown_columns_and_no_sort_keep_the_order() {
        let mut list = rows(&[(Some("b"), 1), (Some("a"), 2)]);
        sort_rows(&mut list, Some("nope".into()), &["name"], key);
        sort_rows(&mut list, None, &["name"], key);
        assert_eq!(names(&list), [Some("b"), Some("a")]);
    }

    #[test]
    fn missing_values_come_first_and_ties_keep_their_order() {
        let mut list = rows(&[(Some("x"), 1), (None, 2), (Some("x"), 3)]);
        sort_rows(&mut list, Some("name".into()), &["name"], key);
        assert_eq!(list.iter().map(|r| r.n).collect::<Vec<_>>(), [2, 1, 3]);
    }
}
