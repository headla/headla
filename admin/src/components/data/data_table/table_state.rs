//! The state of one list: sort, column layout, density, selection, the active
//! row, paging, and the menus and drags in progress. Column settings, density
//! and page size are remembered per user and per list.

use super::columns::{min_width_of, ColumnLayout};
use super::host::{use_table_host, TableHost};
use super::selection::Selection;
use super::sort::{self, Sort};
use super::tip::Tip;
use super::tracks::Needs;
use super::types::{Column, Density, Paging};
use crate::platform::storage;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

/// Rows per page the footer offers.
pub const PAGE_SIZES: [usize; 4] = [10, 25, 50, 100];

/// What is remembered between visits.
#[derive(Clone, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    layout: ColumnLayout,
    /// Empty until the viewer's first visit saves one: the list then starts at its own default.
    #[serde(default)]
    density: Option<Density>,
    #[serde(default)]
    size: Option<usize>,
}

impl Saved {
    /// The saved density, or `default` when none is saved yet.
    fn density_or(&self, default: Density) -> Density {
        self.density.unwrap_or(default)
    }
}

/// A column being resized by dragging its handle.
#[derive(Clone, PartialEq, Debug)]
pub struct Resizing {
    pub key: String,
    pub start_x: f64,
    pub start_width: f64,
    pub min: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Table {
    /// The list's name: it names the saved settings and the elements' ids.
    pub list: Signal<String>,
    pub layout: Signal<ColumnLayout>,
    pub sort: Signal<Sort>,
    pub density: Signal<Density>,
    pub selection: Signal<Selection>,
    /// The row id the keyboard or the last click is on.
    pub active: Signal<Option<String>>,
    /// 1-based, for lists that page on the server.
    pub page: Signal<usize>,
    pub size: Signal<usize>,
    pub menu_open: Signal<bool>,
    /// The heading menu (issue #513): open or not, and the heading and the point it was asked at.
    pub head_open: Signal<bool>,
    pub head_at: Signal<Option<super::head_menu::HeadAt>>,
    pub resizing: Signal<Option<Resizing>>,
    /// The width the content of each column needs, measured when the rows show (`fit.rs`); never saved.
    pub needs: Signal<Needs>,
    /// The tooltip of a cell that is shown now.
    pub tip: Signal<Option<Tip>>,
    /// Counts the pointer's comings and goings, so a tooltip about to close can be kept.
    pub tip_generation: Signal<u32>,
    /// The density the list starts at before the viewer picks one, and goes back to on a reset.
    pub start_density: Density,
}

/// The state for the list `list` with these columns; `default_size` rows per
/// page until the user picks another.
pub fn use_table(list: &str, cols: &[Column], default_size: usize) -> Table {
    use_table_with(list, cols, default_size, Density::default())
}

/// The key the settings of `list` are kept under: the one the host gives (it names the person signed in, so no one sees another's
/// settings), or `headla.table.<list>` without a host.
fn storage_key(host: Option<TableHost>, list: &str) -> String {
    let name = format!("table.{list}");
    match host {
        Some(h) => h.storage_key.call(name),
        None => format!("headla.{name}"),
    }
}

/// [`use_table`] for a list that starts at `start_density` until the viewer picks another density.
pub fn use_table_with(
    list: &str,
    cols: &[Column],
    default_size: usize,
    start_density: Density,
) -> Table {
    let key = storage_key(use_table_host(), list);
    let saved: Saved = use_hook(|| storage::get_json(&key).unwrap_or_default());
    let layout = use_signal(|| saved.layout.clone().fit(cols));
    let density = use_signal(|| saved.density_or(start_density));
    let size = use_signal(|| {
        saved
            .size
            .filter(|s| PAGE_SIZES.contains(s))
            .unwrap_or(default_size)
    });
    let table = Table::use_new_table(list, layout, density, size, start_density);
    use_effect(move || {
        let saved = Saved {
            layout: layout(),
            density: Some(density()),
            size: Some(size()),
        };
        storage::set_json(&key, &saved);
    });
    table
}

impl Table {
    /// A table in its starting state around the saved `layout`, `density` and `size`. Every field is set here, so a new field is
    /// added in one place and no hand-built table (a test's, for one) can miss it. A hook: it calls `use_signal` for each field, so call it
    /// at the top of a component, each time it is drawn and never under a condition. A page calls [`use_table`].
    pub(super) fn use_new_table(
        list: &str,
        layout: Signal<ColumnLayout>,
        density: Signal<Density>,
        size: Signal<usize>,
        start_density: Density,
    ) -> Table {
        Table {
            list: use_signal(|| list.to_string()),
            layout,
            sort: use_signal(|| None),
            density,
            selection: use_signal(Selection::default),
            active: use_signal(|| None),
            page: use_signal(|| 1),
            size,
            menu_open: use_signal(|| false),
            head_open: use_signal(|| false),
            head_at: use_signal(|| None),
            resizing: use_signal(|| None),
            needs: use_signal(Needs::default),
            tip: use_signal(|| None),
            tip_generation: use_signal(|| 0),
            start_density,
        }
    }

    /// Paging on the server by the table's own page and size: a new size goes back to the first page.
    pub fn paging(self, total: usize) -> Paging {
        let (mut page, mut size) = (self.page, self.size);
        Paging {
            page: page(),
            size: size(),
            total,
            on_page: EventHandler::new(move |p| page.set(p)),
            on_size: EventHandler::new(move |n| {
                size.set(n);
                page.set(1);
            }),
        }
    }

    /// Change the column layout (fitted to `cols` first).
    pub fn change(self, cols: &[Column], f: impl FnOnce(&mut ColumnLayout)) {
        let mut layout = self.layout;
        let mut l = layout.peek().clone().reconcile(cols);
        f(&mut l);
        layout.set(l);
    }

    /// A click on a column header: ascending, descending, off.
    pub fn click_header(self, key: &str) {
        let (mut s, mut page) = (self.sort, self.page);
        let next = sort::next(&s.peek(), key);
        s.set(next);
        page.set(1);
    }

    /// Sort by `key` in the direction the heading menu names, from the first page.
    pub fn sort_to(self, key: &str, descending: bool) {
        let (mut s, mut page) = (self.sort, self.page);
        s.set(sort::set(key, descending));
        page.set(1);
    }

    /// The API's `sort` parameter for the current sort.
    pub fn sort_param(self) -> Option<String> {
        sort::param(&self.sort.read())
    }

    /// Set the column's width; `from` is the width it had when the change began, when that was read from the page.
    pub fn resize_to(self, cols: &[Column], key: &str, width: f64, from: Option<f64>) {
        let (min, px) = (min_width_of(cols, key), |w: f64| w.round().max(0.0) as u32);
        self.change(cols, |l| l.resize(key, px(width), min, from.map(px)));
    }

    /// Back to the page's columns and density; every column is as wide as its content again.
    pub fn reset(self, cols: &[Column]) {
        let (mut density, mut layout) = (self.density, self.layout);
        density.set(self.start_density);
        layout.set(ColumnLayout::from_defaults(cols));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! { static KEYS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; }

    fn saved(json: &str) -> Saved {
        serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"))
    }

    /// Ask for the key of list "articles" with a host that prefixes the person (or without a host) and write the key down.
    fn key_in_scope(with_host: bool) {
        fn app_with() -> Element {
            run(true)
        }
        fn app_without() -> Element {
            run(false)
        }
        fn run(with_host: bool) -> Element {
            let host = with_host.then(|| TableHost {
                active: use_signal(|| None),
                storage_key: Callback::new(|n: String| format!("user-7.{n}")),
                text_percent: use_memo(|| 100),
            });
            KEYS.with(|k| k.borrow_mut().push(storage_key(host, "articles")));
            rsx! {}
        }
        let mut dom = VirtualDom::new(if with_host { app_with } else { app_without });
        dom.rebuild(&mut dioxus::core::NoOpMutations);
    }

    #[test]
    fn a_list_keeps_its_settings_under_the_key_of_the_host_or_the_default() {
        // Closest: `an_activated_row_fills_the_panel_of_the_host...` (grid_tests.rs) stubs the same host but reads the panel, not the key.
        KEYS.with(|k| k.borrow_mut().clear());
        key_in_scope(true);
        key_in_scope(false);
        assert_eq!(
            KEYS.with(|k| k.borrow().clone()),
            ["user-7.table.articles", "headla.table.articles"]
        );
    }

    #[test]
    fn the_density_a_viewer_chose_stays_and_a_list_without_one_starts_at_its_own_default() {
        // Nothing saved yet: the list's own starting density.
        assert_eq!(saved("{}").density_or(Density::Compact), Density::Compact);
        assert_eq!(
            Saved::default().density_or(Density::Compact),
            Density::Compact
        );
        // A choice saved before (also by a build that wrote the density always): it wins over the default.
        assert_eq!(
            saved(r#"{"density":"comfortable"}"#).density_or(Density::Compact),
            Density::Comfortable
        );
        assert_eq!(
            saved(r#"{"density":"default"}"#).density_or(Density::Compact),
            Density::Default
        );
    }
}
