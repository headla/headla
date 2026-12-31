//! The grid fills the right panel through the [`TableHost`] the app provides, and works without one (issue #182).

use super::super::columns::ColumnLayout;
use super::super::types::Density;
use super::*;
use std::cell::RefCell;

thread_local! { static SEEN: RefCell<Vec<(String, Option<String>)>> = const { RefCell::new(Vec::new()) }; }

fn row() -> Row {
    Row {
        id: "r1".into(),
        cells: vec![],
        text: vec![],
        title: "Getting started".into(),
        details: vec![("Status".into(), "Published".into())],
        shown: vec![],
        open: None,
        changes: vec![],
    }
}

fn use_t() -> Table {
    Table::use_new_table(
        "t",
        use_signal(ColumnLayout::default),
        use_signal(|| Density::Default),
        use_signal(|| 25),
        Density::Default,
    )
}

/// Activate the row with a host (the panel is filled) or without one, and write down the keyboard row and the panel title.
fn activate_in_scope(with_host: bool) {
    fn app_with() -> Element {
        run(true)
    }
    fn app_without() -> Element {
        run(false)
    }
    fn run(with_host: bool) -> Element {
        let table = use_t();
        let panel = use_signal(|| None);
        let host = with_host.then(|| TableHost {
            active: panel,
            storage_key: Callback::new(|n: String| n),
            text_percent: use_memo(|| 100),
        });
        activate(table, host, &row());
        SEEN.with(|s| {
            s.borrow_mut().push((
                table.active.read().clone().unwrap_or_default(),
                panel.read().as_ref().map(|p: &ActiveRow| p.title.clone()),
            ))
        });
        rsx! {}
    }
    let mut dom = VirtualDom::new(if with_host { app_with } else { app_without });
    dom.rebuild(&mut dioxus::core::NoOpMutations);
}

// The closest test is `a_badge_column_fits_the_longest_action_label` (`app/labels_tests.rs`); it cannot be extended, because it reads
// a label table and this reads what a row does to the host's panel.
#[test]
fn an_activated_row_fills_the_panel_of_the_host_and_is_the_keyboard_row() {
    SEEN.with(|s| s.borrow_mut().clear());
    activate_in_scope(true);
    activate_in_scope(false);
    assert_eq!(
        SEEN.with(|s| s.borrow().clone()),
        [
            ("r1".to_string(), Some("Getting started".to_string())),
            ("r1".to_string(), None), // no host: the keyboard row still moves, the panel stays empty
        ]
    );
}

// Closest test: the one above cannot be extended because it reads the panel; this is the way of the person's text size from the host to the
// width of a column (issue #269).
#[test]
fn the_columns_of_a_list_are_for_the_text_size_of_the_host() {
    use super::super::host::use_columns;
    use crate::components::drawn;
    fn list() -> Element {
        let (columns, percent) = use_columns(&[Column::new("name", "Name").min(101)]);
        let width = columns[0].min;
        rsx! { "{width} at {percent}" }
    }
    fn larger() -> Element {
        let active = use_signal(|| None);
        let text_percent = use_memo(|| 130);
        use_context_provider(|| TableHost {
            active,
            storage_key: Callback::new(|n: String| n),
            text_percent,
        });
        list()
    }
    assert_eq!(drawn(larger).texts, ["132 at 130"]);
    assert_eq!(
        drawn(list).texts,
        ["101 at 100"],
        "no host: the default size"
    );
}
