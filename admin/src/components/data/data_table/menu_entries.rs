//! The lines of the Columns menu (issue #380): every column, or on a phone only the columns a phone draws, each with the columns listed
//! before and after it, and the moves up and down between them. Pure logic, so it is unit-tested.

use super::columns::{ColState, ColumnLayout};
use super::types::Column;

/// One line of the menu: a column as the user left it, and the columns listed before and after it.
#[derive(Clone, PartialEq, Debug)]
pub(super) struct Entry {
    pub state: ColState,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// The lines of the menu: every column with a name (the actions column has none, so it is not listed; issue #489), or on a phone only those a phone draws; showing, hiding or pinning another one would change nothing
/// there (issue #380).
pub(super) fn entries(layout: &ColumnLayout, columns: &[Column], phone: bool) -> Vec<Entry> {
    let listed: Vec<&ColState> = layout
        .columns
        .iter()
        .filter(|st| {
            columns.iter().any(|c| {
                c.key == st.key && !c.label.trim().is_empty() && (!c.hidden_on_phone || !phone)
            })
        })
        .collect();
    let key = |n: usize| listed.get(n).map(|st| st.key.clone());
    (0..listed.len())
        .map(|n| Entry {
            state: listed[n].clone(),
            before: n.checked_sub(1).and_then(key),
            after: key(n + 1),
        })
        .collect()
}

/// On a phone a column moves to the place of the column listed before or after it, past those a phone does not draw.
fn step(layout: &mut ColumnLayout, key: &str, to: Option<&str>) {
    if let Some(to) = to {
        layout.drop_on(key, to);
    }
}

/// A move up (-1) or down (1): past the hidden columns on a wide window, to the next listed column on a phone.
pub(super) fn mover(
    phone: bool,
    key: String,
    delta: i32,
    to: Option<String>,
) -> impl Fn(&mut ColumnLayout) {
    move |l: &mut ColumnLayout| {
        if phone {
            step(l, &key, to.as_deref());
        } else {
            l.move_by(&key, delta);
        }
    }
}

// The closest, `columns_move_past_hidden_ones` in columns_tests.rs, cannot take these lines (that file is at the
// 300-line limit), and which columns the menu lists on a phone is this module's own behaviour (issue #380). They moved here from
// column_menu.rs, which outgrew the limit with the width buttons (issue #248).
#[cfg(test)]
mod tests {
    use super::*;

    fn cols() -> Vec<Column> {
        vec![
            Column::new("title", "Title").grow(),
            Column::new("status", "Status"),
            Column::new("views", "Views").hidden_on_phone(),
            Column::new("notes", "Notes").hidden(),
            Column::new("actions", ""),
        ]
    }

    #[test]
    fn a_phone_lists_only_the_columns_a_phone_draws() {
        let l = ColumnLayout::from_defaults(&cols());
        let keys = |phone: bool| -> Vec<String> {
            entries(&l, &cols(), phone)
                .into_iter()
                .map(|e| e.state.key)
                .collect()
        };
        // Issue #489: the actions column has no name, so it cannot be hidden or moved by name and is not listed.
        assert_eq!(keys(false), ["title", "status", "views", "notes"]);
        assert_eq!(
            keys(true),
            ["title", "status", "notes"],
            "showing or pinning Views would change nothing on a phone"
        );
        let phone = entries(&l, &cols(), true);
        assert_eq!(
            (phone[1].before.as_deref(), phone[1].after.as_deref()),
            (Some("title"), Some("notes")),
            "a move passes Views"
        );
        assert_eq!(
            (phone[0].before.as_deref(), phone[2].after.as_deref()),
            (None, None)
        );
    }

    #[test]
    fn a_label_of_spaces_is_not_a_name() {
        let cols = vec![Column::new("title", "Title"), Column::new("actions", "  ")];
        let l = ColumnLayout::from_defaults(&cols);
        let keys: Vec<String> = entries(&l, &cols, false)
            .into_iter()
            .map(|e| e.state.key)
            .collect();
        assert_eq!(
            keys,
            ["title"],
            "a label of spaces shows no name, so no row"
        );
    }

    #[test]
    fn a_saved_layout_cannot_hide_or_pin_the_column_the_menu_does_not_list() {
        let mut l = ColumnLayout::from_defaults(&cols());
        for st in l.columns.iter_mut().filter(|c| c.key == "actions") {
            st.visible = false;
            st.pinned = true;
        }
        let actions = l
            .reconcile(&cols())
            .columns
            .into_iter()
            .find(|c| c.key == "actions");
        assert_eq!(actions.map(|c| (c.visible, c.pinned)), Some((true, false)));
    }

    #[test]
    fn a_move_on_a_phone_takes_the_place_of_the_next_column_it_lists() {
        let mut l = ColumnLayout::from_defaults(&cols());
        let notes = entries(&l, &cols(), true).remove(2);
        step(&mut l, &notes.state.key, notes.before.as_deref());
        let order: Vec<&str> = l.columns.iter().map(|c| c.key.as_str()).collect();
        assert_eq!(order, ["title", "notes", "status", "views", "actions"]);
    }
}
