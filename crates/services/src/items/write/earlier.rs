//! What the items named earlier in a list do to the links of a later one (issue #1446). A list is planned before any of it is written, so
//! the links the database holds are not yet those the later item will find: the writes planned for the items before it are read too.
//! A row or a target that those writes make has no key yet, so it is named by the write that makes it (`KeyRef::Made`).
//! A request that writes one item has no earlier items, and nothing here changes its plan.

use super::graph::Batch;
use super::link_check::key_in;
use super::link_reads::Current;
use headla_core::*;
use std::collections::{BTreeSet, HashMap, HashSet};

/// A row that can hold a link of an item: is the item its owner, and what it links.
pub(super) struct LinkRow {
    pub row: KeyRef,
    pub owned: bool,
    pub target: Option<KeyRef>,
}

impl Batch {
    /// The next item of a list starts here: what is planned so far belongs to the items before it.
    pub(super) fn start_item(&mut self) {
        self.earlier = self.writes.len();
    }

    /// Does one of the first `before` writes make item `key` of `coll`?
    pub(super) fn makes(&self, before: usize, coll: &str, key: Key) -> bool {
        let mut writes = self.writes.iter().take(before);
        writes.any(|w| w.collection == coll && w.change == Change::Insert(Some(key)))
    }

    /// The row that write `at` is about.
    fn row_at(&self, at: usize) -> Option<KeyRef> {
        self.writes.get(at).map(|w| match w.change {
            Change::Insert(Some(id)) => KeyRef::Known(id),
            Change::Insert(None) => KeyRef::Made(at),
            Change::Update(id) | Change::Delete(id) => id,
        })
    }

    /// The writes planned for the earlier items of the list on items of `coll`, each with the row it is about.
    fn earlier_on<'a>(
        &'a self,
        coll: &'a str,
    ) -> impl DoubleEndedIterator<Item = (KeyRef, &'a Write)> {
        let writes = self.writes.get(..self.earlier).unwrap_or_default();
        let on_coll = writes.iter().enumerate();
        let on_coll = on_coll.filter(move |(_, w)| w.collection == coll);
        on_coll.filter_map(|(at, w)| Some((self.row_at(at)?, w)))
    }

    /// What `w` writes to the link `f`: None when it leaves the field as it is, `Some(None)` when it empties it.
    fn written_to(&self, w: &Write, f: &Field) -> Option<Option<KeyRef>> {
        if let Some((_, at)) = w.refs.iter().find(|(g, _)| g.field == f.field) {
            return Some(self.row_at(*at));
        }
        let in_row = w.row.iter().find(|(g, _)| g.field == f.field);
        let value = match in_row {
            Some((_, ColumnValue::Value(v))) => v,
            // A row that is worked out when the write runs: the values it is worked out from.
            _ => w.recalc.as_ref()?.sent().get(&f.field)?,
        };
        Some(key_in(f, value).map(KeyRef::Known))
    }

    /// The rows of `coll` that are there now and that an earlier item of the list gives to `owner`, through the field `back`.
    pub(super) fn given(&self, coll: &str, back: &Field, owner: Key) -> Vec<Key> {
        let rows = self.earlier_on(coll).filter_map(|(row, w)| {
            let to = self.written_to(w, back)?;
            row.known().filter(|_| to == Some(KeyRef::Known(owner)))
        });
        rows.collect::<BTreeSet<Key>>().into_iter().collect()
    }

    /// The links of `owner` once the earlier items of the list are written. They are rows of `coll`: `back` is the field that holds the
    /// owner and `target` the one that holds what is linked (None where the row itself is). `rows` are those the database holds.
    pub(super) fn after_earlier(
        &self,
        (coll, back, target): (&str, &Field, Option<&Field>),
        owner: Key,
        mut rows: Vec<LinkRow>,
    ) -> Vec<Current> {
        // A row that is named twice counts as it is named first.
        let mut seen = HashSet::new();
        rows.retain(|r| seen.insert(r.row));
        let places = rows.iter().enumerate().map(|(i, r)| (r.row, i));
        let mut places: HashMap<KeyRef, usize> = places.collect();
        for (row, w) in self.earlier_on(coll) {
            let owned = match w.change {
                Change::Delete(_) => Some(false),
                _ => (self.written_to(w, back)).map(|to| to == Some(KeyRef::Known(owner))),
            };
            if owned == Some(true) && !places.contains_key(&row) {
                places.insert(row, rows.len());
                rows.push(LinkRow {
                    row,
                    owned: true,
                    target: target.is_none().then_some(row),
                });
            }
            let Some(r) = places.get(&row).and_then(|i| rows.get_mut(*i)) else {
                continue;
            };
            r.owned = owned.unwrap_or(r.owned);
            if let Some(to) = target.and_then(|f| self.written_to(w, f)) {
                r.target = to;
            }
        }
        let links = rows.into_iter().filter(|r| r.owned).filter_map(|r| {
            let target = r.target?;
            Some(Current { row: r.row, target })
        });
        links.collect()
    }

    /// Does item `id` of `coll` hold a link in `back` once the earlier items of the list are written? `stored` says whether it does now.
    pub(super) fn is_held(&self, coll: &str, id: Key, back: &Field, stored: bool) -> bool {
        let of_item = self
            .earlier_on(coll)
            .filter(|(row, _)| *row == KeyRef::Known(id));
        let mut last = of_item.rev();
        last.find_map(|(_, w)| self.written_to(w, back))
            .map_or(stored, |to| to.is_some())
    }
}
