//! The changes a relation field with no column asks for (one-to-many, many-to-many), planned from what its kind says
//! about where the links are (`RelationKind::link`): create targets, update targets, link and unlink. A link either sets
//! the owner field of a target (the rows are the targets) or adds a row to the junction; an unlink empties that field or
//! removes the row. The caller needs the privilege each of those writes needs; to change links that exist they also need to be
//! able to read them, and what they link has to be something they can read.

use super::super::row::new_item_key;
use super::super::ItemService;
use super::graph::Batch;
use super::held::unnamed;
use super::link_reads::{LinkChange, Named};
use headla_access::checked_write;
use headla_core::model::relations::{self, Link, Nested};
use headla_core::*;
use serde_json::{Map, Value};
use std::collections::HashSet;

impl ItemService {
    /// Plan the change `ch` of the links of a field of `coll`, whose owner is `owner`.
    pub(super) async fn plan_links(
        &self,
        b: &mut Batch,
        coll: &str,
        ch: &LinkChange<'_>,
        owner: KeyRef,
    ) -> ApiResult<()> {
        let (f, n, target, current) = (ch.field, &ch.nested, ch.target, &ch.current);
        let named = Named::read(coll, f, n)?;
        let plan = Plan {
            link: &ch.link,
            target,
            owner,
            who: (&f.field, relations::of(f).is_some_and(|k| k.exclusive())),
        };
        let (wanted, gone) = named.changes(n.replace, current);
        // What leaves goes first: a target that moves from one item to another must be free before it is taken.
        for cur in current.iter().filter(|c| gone.contains(&c.target)) {
            self.plan_remove(b, &plan, cur.row)?;
        }
        self.plan_creates(b, n, &plan).await?;
        let mut linked: HashSet<KeyRef> = current
            .iter()
            .filter(|c| !gone.contains(&c.target))
            .map(|c| c.target)
            .collect();
        let mut new = wanted;
        new.retain(|k| linked.insert(KeyRef::Known(*k)));
        // A target that is changed and linked gets its owner with its change: one write, so its rules judge the values it ends with
        // (issue #1344).
        let taken: HashSet<Key> = match plan.link.direct {
            true => new.iter().copied().collect(),
            false => HashSet::new(),
        };
        let (moved, stay): (Vec<_>, Vec<_>) =
            (named.update.into_iter()).partition(|(id, _)| taken.contains(id));
        let written: HashSet<Key> = moved.iter().map(|(id, _)| *id).collect();
        self.plan_nested_updates(b, target, stay, None).await?;
        let back = self.column(b, &plan.link.collection, &plan.link.owner)?;
        self.plan_nested_updates(b, target, moved, Some((&back, owner)))
            .await?;
        self.plan_adds(b, &plan, &new, &written).await
    }
}

/// What one field's changes need to know: where its links are, the collection of its targets and its owner.
pub(super) struct Plan<'a> {
    pub link: &'a Link,
    pub target: &'a str,
    pub owner: KeyRef,
    /// The name of the field, and whether a target belongs to one item at most (a one-to-one).
    pub who: (&'a str, bool),
}

impl ItemService {
    /// New targets: made with the owner already set (the rows are the targets) or made and then linked.
    async fn plan_creates(&self, b: &mut Batch, n: &Nested, p: &Plan<'_>) -> ApiResult<()> {
        let back = self.column(b, p.link.collection.as_str(), &p.link.owner)?;
        let to = (p.who.0, p.target);
        for item in &n.create {
            if p.link.direct {
                let back = Some((&back, p.owner));
                self.plan_nested_create(b, to, item, back).await?;
            } else {
                let at = self.plan_nested_create(b, to, item, None).await?;
                self.plan_junction(b, p, KeyRef::Made(at))?;
            }
        }
        Ok(())
    }

    /// Link each of the keys `new`, which are not linked yet; a key the caller can not read is refused. The targets `written` have their
    /// owner from their own change already.
    async fn plan_adds(
        &self,
        b: &mut Batch,
        p: &Plan<'_>,
        new: &[Key],
        written: &HashSet<Key>,
    ) -> ApiResult<()> {
        if new.is_empty() {
            return Ok(());
        }
        if !p.link.direct {
            self.readable(b, p.target, new).await?;
        } else if p.who.1 {
            self.free_to_link(b, p, new).await?;
        }
        for key in new.iter().copied().filter(|k| !written.contains(k)) {
            if p.link.direct {
                self.plan_set_owner(b, p, KeyRef::Known(key), Some(p.owner))?;
            } else {
                self.plan_junction(b, p, KeyRef::Known(key))?;
            }
        }
        Ok(())
    }

    /// Take a link away: empty the owner field of the target, or remove the junction row.
    fn plan_remove(&self, b: &mut Batch, p: &Plan<'_>, row: KeyRef) -> ApiResult<()> {
        if p.link.direct {
            return self.plan_set_owner(b, p, row, None);
        }
        self.plan_delete(b, &p.link.collection, row)
    }

    /// Set (or empty) the field of target `id` that holds the key of the owner, as a change of that item on its own would.
    fn plan_set_owner(
        &self,
        b: &mut Batch,
        p: &Plan<'_>,
        id: KeyRef,
        to: Option<KeyRef>,
    ) -> ApiResult<()> {
        let coll = p.link.collection.as_str();
        let field = self.column(b, coll, &p.link.owner)?;
        let (a, c) = b.may(coll, privileges::UPDATE)?;
        let value = to.map_or(Value::Null, |key| key.value_in(&field));
        let sent = Map::from_iter([(field.field.clone(), value)]);
        let filled = unnamed(checked_write(
            &a,
            &c,
            &b.caller,
            privileges::UPDATE,
            &sent,
            b.now,
        ))?;
        let held: Vec<(Field, KeyRef)> = to.map(|key| (field, key)).into_iter().collect();
        self.plan_item(b, &c, Change::Update(id), (filled, vec![]), &held)?;
        Ok(())
    }

    /// A new junction row that links the owner to `target`.
    fn plan_junction(&self, b: &mut Batch, p: &Plan<'_>, target: KeyRef) -> ApiResult<()> {
        let coll = p.link.collection.as_str();
        let (own, other) = (
            self.column(b, coll, &p.link.owner)?,
            self.column(b, coll, &p.link.target)?,
        );
        let (a, c) = b.may(coll, privileges::INSERT)?;
        let sent = Map::from_iter([
            (own.field.clone(), p.owner.value_in(&own)),
            (other.field.clone(), target.value_in(&other)),
        ]);
        let filled = unnamed(checked_write(
            &a,
            &c,
            &b.caller,
            privileges::INSERT,
            &sent,
            b.now,
        ))?;
        // A junction makes the key of each link; the m2m recipe refuses a junction whose keys are typed in (issue #509).
        if c.id_spec().given_by_person() {
            return Err(ApiError::invalid_payload(format!(
                "The junction collection {coll} needs keys typed in, so a link can't be made through it."
            )));
        }
        let change = Change::Insert(new_item_key(None, &c, &b.caller)?);
        self.plan_item(
            b,
            &c,
            change,
            (filled, vec![]),
            &[(own, p.owner), (other, target)],
        )?;
        Ok(())
    }
}
