//! What planning the links of a relation field reads: the links an item has now, the field a relation names, and the targets a
//! caller may link. All reads go through the item repository as the caller, so grants and row-level security decide.

use super::super::ItemService;
use super::earlier::LinkRow;
use super::graph::{nested_of, size_of, Batch};
use super::link_check::key_in;
use super::links::Plan;
use headla_core::error::no_item_to_link;
use headla_core::model::nested::related_key;
use headla_core::model::relations::{self, Link, Nested};
use headla_core::*;
use headla_db::Reader;
use serde_json::{Map, Value};
use std::collections::HashSet;

/// A link that exists: the row that holds it and the key of the target.
#[derive(Debug, Clone, Copy)]
pub(super) struct Current {
    pub row: KeyRef,
    pub target: KeyRef,
}

/// The keys a nested change names, each read as a key of the related collection (issue #996).
pub(super) struct Named<'a> {
    link: Vec<Key>,
    unlink: Vec<Key>,
    /// The items to change, each with its key.
    pub update: Vec<(Key, &'a Value)>,
}

impl<'a> Named<'a> {
    /// Read the keys `n` names for field `f` of `coll`. A key of another kind is refused at the field, so this runs before any query.
    pub(super) fn read(coll: &str, f: &Field, n: &'a Nested) -> ApiResult<Named<'a>> {
        let keys = |list: &[Value]| -> ApiResult<Vec<Key>> {
            list.iter().map(|v| related_key(coll, f, v)).collect()
        };
        let changed = |u: &'a Value| Ok((related_key(coll, f, &u["id"])?, u));
        Ok(Named {
            link: keys(&n.link)?,
            unlink: keys(&n.unlink)?,
            update: n.update.iter().map(changed).collect::<ApiResult<_>>()?,
        })
    }

    /// What the change links (the keys it names, and the items it updates when it names the whole set: `replace`) and what it
    /// unlinks (the keys it names, and everything linked now that it leaves out when it names the whole set).
    pub(super) fn changes(
        &self,
        replace: bool,
        current: &[Current],
    ) -> (Vec<Key>, HashSet<KeyRef>) {
        let mut wanted = self.link.clone();
        let refs = |keys: &[Key]| {
            keys.iter()
                .copied()
                .map(KeyRef::Known)
                .collect::<HashSet<_>>()
        };
        let mut gone = refs(&self.unlink);
        if replace {
            wanted.extend(self.update.iter().map(|(id, _)| *id));
            let named = refs(&wanted);
            let left = current.iter().map(|c| c.target);
            gone.extend(left.filter(|t| !named.contains(t)));
        }
        (wanted, gone)
    }

    /// Does the change link and unlink nothing, given what is linked now?
    fn keeps(&self, replace: bool, current: &[Current]) -> bool {
        let (wanted, gone) = self.changes(replace, current);
        let mut linked = current.iter().map(|c| c.target);
        wanted.iter().all(|id| is_linked(current, id)) && !linked.any(|id| gone.contains(&id))
    }

    /// Does an item to change name the field that holds its own link (`back`) with a value that links it to `owner` or takes it away?
    /// A value that is no key links to nothing; the write of the item refuses it.
    fn moves(&self, back: &Field, owner: Key, current: &[Current]) -> bool {
        self.update.iter().any(|(id, item)| {
            item.get(&back.field)
                .is_some_and(|v| (key_in(back, v) == Some(owner)) != is_linked(current, id))
        })
    }
}

fn is_linked(current: &[Current], target: &Key) -> bool {
    current.iter().any(|c| c.target == KeyRef::Known(*target))
}

/// What a write asks of one field with no column, with the links there are. They are read once for each write: the lock on the field and
/// the plan of its links have to judge the same ones, or a link made in between would pass the lock and then be taken away.
pub(super) struct LinkChange<'a> {
    pub field: &'a Field,
    pub link: Link,
    /// The collection of the targets.
    pub target: &'a str,
    pub nested: Nested,
    pub current: Vec<Current>,
}

impl ItemService {
    /// What the write `obj` of an item of `c` asks of its fields with no column. `owner` is the item; one that is not made yet has no links.
    pub(super) async fn link_changes<'a>(
        &self,
        b: &Batch,
        c: &'a Collection,
        obj: &Map<String, Value>,
        owner: KeyRef,
    ) -> ApiResult<Vec<LinkChange<'a>>> {
        let mut changes = vec![];
        for field in c.fields.iter().filter(|f| !f.has_column()) {
            let Some(value) = obj.get(&field.field) else {
                continue;
            };
            let nested = nested_of(field, value)?;
            let link = relations::of(field).and_then(|kind| kind.link(field));
            let (Some(link), Some(target)) = (link, field.related_collection.as_deref()) else {
                let why = "This relation is not set up.";
                return Err(ApiError::field(&field.field, why));
            };
            let size = size_of(field, &nested)?;
            Named::read(&c.collection, field, &nested)?;
            // A change that names nothing reads nothing.
            let current = match owner {
                KeyRef::Known(k) if size > 0 || nested.replace => {
                    self.current_links(b, (field, &link), k).await?
                }
                _ => vec![],
            };
            changes.push(LinkChange {
                field,
                link,
                target,
                nested,
                current,
            });
        }
        Ok(changes)
    }

    /// The fields among `changes`, of the update of item `owner` of `c`, whose links stay as they are: a lock on such a field lets the
    /// update pass. Only a field with rules can be locked, so the others are not looked at.
    pub(super) fn kept_links(
        &self,
        b: &Batch,
        c: &Collection,
        changes: &[LinkChange<'_>],
        owner: Key,
    ) -> ApiResult<Vec<String>> {
        let mut kept = vec![];
        for ch in changes.iter().filter(|ch| !ch.field.rules.is_empty()) {
            let named = Named::read(&c.collection, ch.field, &ch.nested)?;
            let mut keeps = ch.nested.create.is_empty();
            keeps &= named.keeps(ch.nested.replace, &ch.current);
            if ch.link.direct {
                let back = self.column(b, &ch.link.collection, &ch.link.owner)?;
                keeps &= !named.moves(&back, owner, &ch.current);
            }
            if keeps {
                kept.push(ch.field.field.clone());
            }
        }
        Ok(kept)
    }

    /// The links of field `f` the owner has when its write runs, read as the caller (so the caller needs to be able to read them).
    async fn current_links(
        &self,
        b: &Batch,
        (f, link): (&Field, &Link),
        owner: Key,
    ) -> ApiResult<Vec<Current>> {
        b.access.require(&b.caller, &link.collection, "select")?;
        let reader = Reader {
            snap: &b.access.snap,
            caller: &b.caller,
        };
        let (coll, back) = (link.collection.as_str(), link.owner.as_str());
        let rows = self
            .items
            .linked(&reader, coll, (back, None), (&[owner], &Keep::whole()))
            .await?;
        let back = self.column(b, coll, back)?;
        let target = match link.direct {
            true => None,
            false => Some(self.column(b, coll, &link.target)?),
        };
        // What a junction row links is read, for the rows an earlier item of the list gives to the owner.
        let given = match target {
            Some(_) => b.given(coll, &back, owner),
            None => vec![],
        };
        let given = match given.is_empty() {
            true => vec![],
            false => {
                self.items
                    .by_ids(&reader, coll, (&given, &Keep::whole()))
                    .await?
            }
        };
        let row_kind = b.access.collection(coll).map(|c| c.id_spec().key_kind());
        let row_kind = row_kind.unwrap_or_default();
        let target_kind = f.related_key.unwrap_or_default();
        let link_row = |r: &Item, owned: bool| {
            let to = r.get(&link.target).and_then(|v| target_kind.key_of(v));
            Some(LinkRow {
                row: KeyRef::Known(row_kind.key_of(r.get("id")?)?),
                owned,
                target: to.map(KeyRef::Known),
            })
        };
        // A row given to the owner that it held before is in both: the first says what the database holds.
        let stored = rows.iter().filter_map(|r| link_row(r, true));
        let given = given.iter().filter_map(|r| link_row(r, false));
        let stored = stored.chain(given).collect();
        Ok(b.after_earlier((coll, &back, target.as_ref()), owner, stored))
    }

    /// The field `name` of collection `coll`, which the relation names.
    pub(super) fn column(&self, b: &Batch, coll: &str, name: &str) -> ApiResult<Field> {
        b.access
            .collection(coll)
            .and_then(|c| c.field(name))
            .cloned()
            .ok_or_else(|| {
                ApiError::internal(format!(
                    "The relation names \"{coll}.{name}\", which is not there."
                ))
            })
    }

    /// Every key is an item the caller can read that no other item holds (a one-to-one): a target that is held is refused
    /// with a conflict that names the field, and nothing is moved from one item to another behind the caller's back.
    pub(super) async fn free_to_link(
        &self,
        b: &Batch,
        p: &Plan<'_>,
        keys: &[Key],
    ) -> ApiResult<()> {
        let reader = Reader {
            snap: &b.access.snap,
            caller: &b.caller,
        };
        let found = self
            .items
            .by_ids(&reader, p.target, (keys, &Keep::whole()))
            .await?;
        let held: HashSet<Key> = found
            .iter()
            .filter(|r| r.get(&p.link.owner).is_some_and(|v| !v.is_null()))
            .filter_map(pk)
            .collect();
        let back = self.column(b, p.target, &p.link.owner)?;
        for k in keys {
            let there = found.iter().filter_map(pk).any(|id| id == *k);
            if !there && !b.makes(b.earlier, p.target, *k) {
                return Err(ApiError::invalid_payload(no_item_to_link(k, p.target)));
            }
            if b.is_held(p.target, *k, &back, held.contains(k)) {
                return Err(ApiError::conflict(format!(
                    "Field \"{}\": item {k} of \"{}\" is already linked to another item.",
                    p.who.0, p.target
                )));
            }
        }
        Ok(())
    }

    /// Those of `keys` that are items of `coll` the caller can read, in one query.
    pub(super) async fn seen(
        &self,
        b: &Batch,
        coll: &str,
        keys: &[Key],
    ) -> ApiResult<HashSet<Key>> {
        let reader = Reader {
            snap: &b.access.snap,
            caller: &b.caller,
        };
        let found = self
            .items
            .by_ids(&reader, coll, (keys, &Keep::whole()))
            .await?;
        Ok(found.iter().filter_map(pk).collect())
    }

    /// Every key is an item of `coll` the caller can read, or one that an earlier item of the list makes.
    pub(super) async fn readable(&self, b: &Batch, coll: &str, keys: &[Key]) -> ApiResult<()> {
        let seen = self.seen(b, coll, keys).await?;
        match keys
            .iter()
            .find(|k| !seen.contains(k) && !b.makes(b.earlier, coll, **k))
        {
            Some(k) => Err(ApiError::invalid_payload(no_item_to_link(k, coll))),
            None => Ok(()),
        }
    }
}
