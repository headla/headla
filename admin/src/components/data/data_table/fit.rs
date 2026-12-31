//! The first layout of a list (issue #248): when its rows show, the width the content of every visible column needs is measured, and
//! the grid gives each column nobody sized that width (`tracks.rs`). The widths are measured again when other rows or columns show,
//! and whenever the cells show something else (a badge, a picture that loads): the grid is watched. A measured width is not saved, except
//! that a pinned column nobody sized keeps the width it is drawn with, so other rows never move it (issue #1213). A width a person sets is
//! kept too.

use super::column_menu::PHONE;
use super::columns::View;
use super::pins::{keep_widths, without_width};
use super::resize::header_id;
use super::table_state::Table;
use super::tracks::Needs;
use super::types::{Column, Row};
use crate::components::follow_fonts;
use crate::platform::measure::needed_widths;
use crate::platform::media::use_min_width;
use crate::platform::text::fonts_ready;
use crate::platform::watch::{watch_grid, GridWatch};
use dioxus::prelude::*;
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// Measure the content of the visible columns of `view` once the rows are there (`ready`), and again whenever what they show changes:
/// other rows, other columns, the same ones in another language, another row height or text size (`percent`), other content in the cells, or
/// a font that arrives, or a window that crosses the width of a phone, whose cards have no headings to measure. A pinned column that has no
/// width yet then keeps the one it is drawn with (issue #1213).
pub fn use_content_widths(
    table: Table,
    (columns, view): (&[Column], &View),
    rows: &[Row],
    (ready, percent): (bool, u32),
) {
    let columns = columns.to_vec();
    let shown: Vec<String> = view.cols.iter().map(|c| c.key.clone()).collect();
    let wide = use_min_width(PHONE + 1);
    // The row height changes the padding of the cells, so their widths too.
    let density = table.density.read().name();
    let words = (percent, wide(), words_of(view, rows, density));
    let changed = use_watch(table, shown.first().cloned(), ready);
    use_effect(use_reactive!(|(shown, words, ready, columns)| {
        // The widths depend on what the cells show: `words` and `changed` are only reasons to measure again.
        let _ = (words, changed());
        follow_fonts();
        if !ready {
            return;
        }
        let waiting = without_width(&table.layout.peek());
        if !waiting.is_empty() {
            // New widths are drawn first: this runs again after that, and finds them unchanged.
            let _ = table.needs.read();
        }
        if !measure(table, &shown) && fonts_ready() {
            keep_widths(table, &columns, &waiting);
        }
    }));
}

/// A count that goes up whenever the cells of the grid change on the page, watched from the header cell of `first` once the rows show.
fn use_watch(table: Table, first: Option<String>, ready: bool) -> Signal<u64> {
    let changed = use_signal(|| 0u64);
    let watch: Rc<RefCell<Option<GridWatch>>> = use_hook(Rc::default);
    let kept = watch.clone();
    use_effect(use_reactive!(|(first, ready)| {
        let mut bump = changed;
        let head = first
            .filter(|_| ready)
            .map(|k| header_id(&table.list.peek(), &k));
        // A new watch replaces the old one, which stops when dropped.
        *kept.borrow_mut() = head.and_then(|id| watch_grid(&id, move || *bump.write() += 1));
    }));
    use_drop(move || drop(watch.borrow_mut().take()));
    changed
}

/// A fingerprint of what the columns show: their labels, the text of every cell and the row height.
fn words_of(view: &View, rows: &[Row], density: &str) -> u64 {
    let mut h = DefaultHasher::new();
    density.hash(&mut h);
    for c in &view.cols {
        c.label.hash(&mut h);
    }
    for r in rows {
        r.id.hash(&mut h);
        r.text.hash(&mut h);
    }
    h.finish()
}

/// Measure every column in `shown` in one pass and keep the widths, when they differ from the ones kept. Says whether they did.
fn measure(table: Table, shown: &[String]) -> bool {
    let list = table.list.peek().clone();
    let ids: Vec<String> = shown.iter().map(|key| header_id(&list, key)).collect();
    let measured: Needs = shown
        .iter()
        .zip(needed_widths(&ids))
        .filter_map(|(key, need)| Some((key.clone(), need?.ceil().max(0.0) as u32)))
        .collect();
    let mut needs = table.needs;
    let new = *needs.peek() != measured;
    if new {
        needs.set(measured);
    }
    new
}
