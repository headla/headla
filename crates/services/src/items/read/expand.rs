//! The deep read: picking the fields a caller asked for and may see, and expanding relations written as `author.name` or
//! `author.*`. The service asks the relation kind for the keys of a batch of rows, reads each target collection through the
//! ordinary item read of the repository (`by_ids`: one read for the whole batch, in the caller's database role, so row-level
//! security applies), applies the caller's grants and column grants to the targets, and asks the kind to attach them. A
//! kind never reads target rows, so no kind can go round the checks made here (issue #198). A field with no column
//! (one-to-many, many-to-many) holds no key: the kind says where the rows that link back are (`link`), they are read the
//! same way (the caller needs the grant on that collection, and its row-level security applies), and the keys found in
//! them are what the targets are read for (issue #217).

use super::related::{Count, Related, Shown};
use headla_access::{visible, Access};
use headla_core::model::recipes::m2m::{has_link_order, LINK_ORDER};
use headla_core::model::relations;
use headla_core::*;
use headla_db::{ItemRepository, Reader};
use serde_json::Value;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;

type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// `fields` split into: all (`*`), plain names, and relation -> nested field list.
#[derive(Default)]
pub(super) struct Wanted {
    pub all: bool,
    pub picked: Vec<String>,
    pub nested: Vec<(String, Vec<String>)>,
}

pub(super) fn wanted(fields: &[String]) -> Wanted {
    let mut w = Wanted::default();
    for f in fields {
        match f.split_once('.') {
            None if f == "*" => w.all = true,
            None => w.picked.push(f.clone()),
            Some(("*", _)) => w.all = true,
            Some((root, rest)) => match w.nested.iter_mut().find(|(n, _)| n == root) {
                Some((_, list)) => list.push(rest.to_string()),
                None => w.nested.push((root.to_string(), vec![rest.to_string()])),
            },
        }
    }
    w
}

/// A read in progress: who reads, with what the checks need.
pub(super) struct Reading<'a> {
    pub access: &'a Access,
    pub caller: &'a Caller,
    pub reader: &'a Reader<'a>,
    pub items: &'a dyn ItemRepository,
    /// The most items the lists of linked items of the answer hold together (issue #1490), and all its items (issue #1565).
    pub max_limit: MaxLimit,
    /// The memory of the items read to be shown in others, for every field and level of the answer together (issue #1731).
    pub shown_so_far: ShownSoFar,
}

impl<'a> Reading<'a> {
    /// The rows as the caller sees them: the fields asked for, the columns the caller may read, relations expanded. A refusal when the
    /// lists of linked items, all the items together, or the memory of those shown in others are more than an answer holds; an item counts
    /// once for each row that shows it.
    pub(super) async fn project(
        &self,
        coll: &str,
        rows: Vec<Item>,
        fields: &[String],
    ) -> ApiResult<Vec<Value>> {
        let shown = self.level(coll, rows, fields, 0).await?;
        Ok(shown.into_iter().map(|s| s.value).collect())
    }

    /// [`Reading::project`] for the rows `depth` relations deep, with what each of them counts.
    fn level<'b>(
        &'b self,
        coll: &'b str,
        rows: Vec<Item>,
        fields: &'b [String],
        depth: usize,
    ) -> BoxFut<'b, ApiResult<Vec<Shown>>> {
        Box::pin(async move {
            let Some(full) = self.access.snap.collection(coll) else {
                let plain = |row| Shown {
                    value: Value::Object(row),
                    holds: Count::ONE,
                };
                return Ok(rows.into_iter().map(plain).collect());
            };
            let c = visible(&self.access.snap, full, self.caller, "select");
            let w = wanted(fields);
            let related = self.related(&c, &w, (&rows, depth)).await?;
            // A field with no column is there only when it is named (`*` does not read link rows for every item).
            let shown: Vec<&Field> = c
                .fields
                .iter()
                .filter(|f| {
                    let named = w.picked.contains(&f.field) || related.is_expanded(&f.field);
                    named || (w.all && f.has_column())
                })
                .collect();
            let counts = related.count(&shown, &rows, self.max_limit)?;
            let value = |row: &Item| {
                let pair = |f: &&Field| (f.field.clone(), related.value(f, row));
                Value::Object(shown.iter().map(pair).collect())
            };
            Ok(rows
                .iter()
                .zip(counts)
                .map(|(row, holds)| Shown {
                    value: value(row),
                    holds,
                })
                .collect())
        })
    }

    /// What the relation fields of `rows` that `w` names hold: the keys, and the targets of those with fields of their own.
    async fn related(
        &self,
        c: &Collection,
        w: &Wanted,
        (rows, depth): (&[Item], usize),
    ) -> ApiResult<Related> {
        let mut related = Related::default();
        for f in c.fields.iter().filter(|f| !f.has_column()) {
            if w.picked.contains(&f.field) || w.nested.iter().any(|(n, _)| *n == f.field) {
                related.hold(&f.field, self.held(f, rows).await?);
            }
        }
        for (name, sub) in &w.nested {
            let Some(f) = c.field(name) else { continue };
            let (Some(kind), Some(rel)) = (relations::of(f), f.related_collection.as_deref())
            else {
                continue;
            };
            if depth >= MAX_RELATION_DEPTH {
                continue;
            }
            let keys = related
                .held_keys(name)
                .unwrap_or_else(|| kind.keys(rows, f));
            related.expand(name, self.targets((name, rel), keys, (sub, depth)).await?);
        }
        Ok(related)
    }

    /// The keys of the targets of each row for a field with no column, read from the rows that link back to it. Empty
    /// when the caller may not read those rows (no read is made then), and a refusal when there are more than an answer holds.
    async fn held(&self, f: &Field, rows: &[Item]) -> ApiResult<HashMap<Key, Vec<Key>>> {
        let mut by_row: HashMap<Key, Vec<Key>> = HashMap::new();
        let Some(link) = relations::of(f).and_then(|k| k.link(f)) else {
            return Ok(by_row);
        };
        if !self.may_read_links(&link) {
            return Ok(by_row);
        }
        let most = Some(self.max_limit.rows(-1));
        let from = self.access.snap.collection(&link.collection);
        let has_order = from.is_some_and(has_link_order);
        let mut columns = vec![link.owner.as_str(), link.target.as_str()];
        columns.extend(has_order.then_some(LINK_ORDER));
        let keep = Keep::columns(&columns);
        let owners: Vec<Key> = rows.iter().filter_map(pk).collect();
        let mut found = self
            .items
            .linked(
                self.reader,
                &link.collection,
                (&link.owner, most),
                (&owners, &keep),
            )
            .await?;
        self.max_limit.check_linked(&f.field, found.len())?;
        // The link rows come in the order of their keys. The `link_order` of a junction gives the order of linking whatever its
        // keys are (issue #286); one of a person's own does not (issue #1969). A link collection without that order, and with
        // keys that do not keep it either, has its targets put in the order of their own keys: the same answer on every read.
        if has_order {
            let order = |row: &Item| {
                row.get(LINK_ORDER)
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            };
            found.sort_by_key(order);
        }
        for row in &found {
            let key = |column: &str| row.get(column).and_then(Key::read_value);
            if let (Some(owner), Some(target)) = (key(&link.owner), key(&link.target)) {
                by_row.entry(owner).or_default().push(target);
            }
        }
        let ordered = has_order || from.is_none_or(|c| c.id_spec().creation_order());
        if !ordered {
            by_row
                .values_mut()
                .for_each(|targets| targets.sort_unstable());
        }
        Ok(by_row)
    }

    /// May the caller read the link rows: the grant on their collection and on the two columns that link.
    fn may_read_links(&self, link: &relations::Link) -> bool {
        let snap = &self.access.snap;
        let Some(full) = snap.collection(&link.collection) else {
            return false;
        };
        if !self.access.can(self.caller, &link.collection, "select") {
            return false;
        }
        let seen = visible(snap, full, self.caller, "select");
        [&link.owner, &link.target]
            .iter()
            .all(|column| *column == "id" || seen.field(column).is_some())
    }

    /// The targets of the field `name` for the keys, expanded further, by key. Empty when the caller may not read the collection (no read is
    /// made then) or no key is left.
    async fn targets(
        &self,
        (name, rel): (&str, &str),
        keys: Vec<Key>,
        (sub, depth): (&[String], usize),
    ) -> ApiResult<Vec<(Key, Shown)>> {
        if keys.is_empty() || !self.access.can(self.caller, rel, "select") {
            return Ok(vec![]);
        }
        // Every target is shown at least once, so targets that take too much memory are refused while they are read (issue #1687),
        // together with those of the fields and levels read before.
        let seen = self.access.snap.collection(rel);
        let seen = seen.map(|c| visible(&self.access.snap, c, self.caller, "select"));
        let keep = Keep::shown(name, seen.as_ref(), sub, &self.shown_so_far);
        let rows = self.items.by_ids(self.reader, rel, (&keys, &keep)).await?;
        let ids: Vec<Option<Key>> = rows.iter().map(pk).collect();
        let shown = self.level(rel, rows, sub, depth + 1).await?;
        let by_key = ids.into_iter().zip(shown);
        Ok(by_key
            .filter_map(|(id, s)| Some((id?, s.counted_whole())))
            .collect())
    }
}

#[cfg(test)]
#[path = "expand_tests.rs"]
mod tests;
