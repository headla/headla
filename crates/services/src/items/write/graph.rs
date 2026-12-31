//! Writing an item together with what its relation fields ask for, as one batch in one transaction (issue #217): the
//! item, the items its fields create or update, and the links they add or remove. Every write of the batch goes through the
//! same checks as a write of its own (the privilege on its collection, the column grants, the fields that exist, the value
//! checks), and row-level security decides each row when the batch runs. One refusal undoes all of it.

use super::super::row::{new_item_key, payload};
use super::super::{item_event, ItemService};
use super::held::{unnamed, with_back};
use super::link_check::Asked;
use super::link_reads::LinkChange;
use super::ruled::{columns_of, is_ruled, ruled_later};
use crate::shared::crud::CrudService;
use headla_access::{checked_write, only_known, Access, Filled};
use headla_core::model::nested::related_key;
use headla_core::model::relations::{self, Nested, Phase};
use headla_core::*;
use serde_json::Value;
use std::sync::Arc;

/// Most items one relation field may create, update or link in one request.
const MOST_PER_FIELD: usize = 1000;

/// Most writes one request may make in all, nested items and links included.
const MOST_WRITES: usize = 5000;

/// How many items and keys `n`, the change of field `f`, names: refused above [`MOST_PER_FIELD`].
pub(super) fn size_of(f: &Field, n: &Nested) -> ApiResult<usize> {
    let size = n.create.len() + n.update.len() + n.link.len() + n.unlink.len();
    if size > MOST_PER_FIELD {
        let why = format!("At most {MOST_PER_FIELD} items can be changed at once.");
        return Err(ApiError::field(&f.field, why));
    }
    Ok(size)
}

/// What `value`, written to field `f`, asks of the links of `f`.
pub(super) fn nested_of(f: &Field, value: &Value) -> ApiResult<Nested> {
    let kind = relations::of(f).ok_or_else(ApiError::forbidden)?;
    kind.parse_nested(value)
        .map_err(|why| ApiError::field(f.field.as_str(), why))
}

/// Refuse a request that makes more than [`MOST_WRITES`] writes.
pub(super) fn within_most_writes(writes: usize) -> ApiResult<()> {
    if writes > MOST_WRITES {
        let why = format!("One request can make at most {MOST_WRITES} changes.");
        return Err(ApiError::invalid_payload(why));
    }
    Ok(())
}

/// The writes planned so far, with who asks and what they may do.
pub(super) struct Batch {
    pub access: Arc<Access>,
    pub caller: Caller,
    pub writes: Vec<Write>,
    /// The values the writes hold, each once, however many items a request gives them to (issue #1606).
    pub values: ValuePool,
    /// How many of the writes belong to the earlier items of a list (`start_item`); 0 in a request that writes one item.
    pub earlier: usize,
    /// The links the request asks for in its own words, checked before the writes run.
    pub links: Vec<Asked>,
    /// The time of the request, in seconds since 1970.
    pub now: i64,
}

impl Batch {
    pub(super) fn new(access: Arc<Access>, caller: &Caller, now: i64) -> Batch {
        Batch {
            access,
            caller: caller.clone(),
            writes: vec![],
            values: ValuePool::default(),
            earlier: 0,
            links: vec![],
            now,
        }
    }

    /// The access the batch is planned with and collection `coll`, once the caller is found to hold `privilege` on it.
    pub(super) fn may(&self, coll: &str, privilege: &str) -> ApiResult<(Arc<Access>, Collection)> {
        let c = self.writable(coll, privilege)?.clone();
        Ok((self.access.clone(), c))
    }

    /// Collection `coll`, once the caller is found to hold `privilege` on it.
    pub(super) fn writable(&self, coll: &str, privilege: &str) -> ApiResult<&Collection> {
        let c = (self.access.collection(coll)).ok_or_else(ApiError::forbidden)?;
        self.access.require(&self.caller, coll, privilege)?;
        Ok(c)
    }

    /// Add a write; its index is the key later writes refer to. The one place a batch grows, so planning stops at the first write over
    /// [`MOST_WRITES`]: a short body can ask for millions of them (the same links for every item of a list).
    pub(super) fn push(&mut self, write: Write) -> ApiResult<usize> {
        let at = self.writes.len();
        within_most_writes(at + 1)?;
        self.writes.push(write);
        Ok(at)
    }
}

impl ItemService {
    /// Add the write `change` of `coll` to the batch, with its activity entry: the entry keeps for the outbox the event the
    /// change announces once committed, from the same table as the announcement (issue #813). Returns its index.
    pub(super) fn plan_write(
        &self,
        b: &mut Batch,
        coll: &str,
        change: Change,
        (row, refs): (Row, Vec<(Field, usize)>),
        mut audit: Audit,
    ) -> ApiResult<usize> {
        self.carry(&mut audit, change.event());
        b.push(Write {
            collection: coll.to_string(),
            change,
            row,
            refs,
            audit,
            recalc: None,
        })
    }

    /// Plan the write that makes or changes (`change`) an item of `c` with the values of `filled`, the one way a batch writes an item: in
    /// a collection with formulas or rules its row is worked out when the batch runs (`Recalc`). `held` are the links in those values;
    /// the keys that earlier writes make are filled in then. `kept` are the fields whose links an update leaves as they are (`kept_links`).
    /// Returns the index of the write.
    pub(super) fn plan_item(
        &self,
        b: &mut Batch,
        c: &Collection,
        change: Change,
        (mut filled, kept): (Filled, Vec<String>),
        held: &[(Field, KeyRef)],
    ) -> ApiResult<usize> {
        let coll = c.collection.as_str();
        let (new, action) = match &change {
            Change::Update(_) => (false, "update"),
            _ => (true, "create"),
        };
        let audit = Audit::new_item(&b.caller, action, coll);
        let ruled = is_ruled(c);
        let mut row = match ruled {
            true => Row::new(),
            false => {
                let row = columns_of(c, new, &filled.values);
                filled.columns(row.map_err(|e| only_known(&b.access, c, &b.caller, e))?)
            }
        };
        let mut refs = vec![];
        for (f, key) in held {
            if let KeyRef::Made(at) = key {
                row.retain(|(g, _)| g.field != f.field);
                refs.push((f.clone(), *at));
            }
        }
        for (_, value) in &mut row {
            if let ColumnValue::Value(v) = value {
                *v = b.values.share(v.clone());
            }
        }
        let at = self.plan_write(b, coll, change, (row, refs), audit)?;
        if ruled {
            let sent = b.values.share_all(std::mem::take(&mut filled.values));
            b.writes[at].recalc = Some(ruled_later(c, sent, (filled, kept), b.now));
        }
        Ok(at)
    }

    /// Plan the creation of an item (`back`: the field of it that holds the key of its owner, and the owner) and of
    /// what its relation fields write. Returns the index of the write that makes it. Items nest, so a call from within a plan is boxed.
    pub(super) async fn plan_create(
        &self,
        b: &mut Batch,
        coll: &str,
        data: &Value,
        back: Option<(&Field, KeyRef)>,
    ) -> ApiResult<usize> {
        let c = b.writable(coll, privileges::INSERT)?.clone();
        let sent = payload(data)?;
        let values = self.plan_before(b, (&c, privileges::INSERT), sent, back);
        let (filled, held) = values.await?;
        let change = Change::Insert(new_item_key(Some(sent), &c, &b.caller)?);
        let at = self.plan_item(b, &c, change, (filled, vec![]), &held)?;
        b.links.push(Asked::of(at, &c, sent, back.map(|(f, _)| f)));
        let changes = self.link_changes(b, &c, sent, KeyRef::Made(at)).await?;
        self.plan_fields(b, &c, &changes, KeyRef::Made(at)).await?;
        Ok(at)
    }

    /// Plan the update of item `id` and of what its relation fields write. `back` as in [`plan_create`](Self::plan_create). Returns the index of
    /// the write that changes it.
    pub(super) async fn plan_update(
        &self,
        b: &mut Batch,
        coll: &str,
        id: Key,
        data: &Value,
        back: Option<(&Field, KeyRef)>,
    ) -> ApiResult<usize> {
        let c = b.writable(coll, privileges::UPDATE)?.clone();
        let sent = payload(data)?;
        let values = self.plan_before(b, (&c, privileges::UPDATE), sent, back);
        let (filled, held) = values.await?;
        let changes = self.link_changes(b, &c, sent, KeyRef::Known(id)).await?;
        let kept = self.kept_links(b, &c, &changes, id)?;
        let at = self.plan_item(
            b,
            &c,
            Change::Update(KeyRef::Known(id)),
            (filled, kept),
            &held,
        )?;
        b.links.push(Asked::of(at, &c, sent, back.map(|(f, _)| f)));
        self.plan_fields(b, &c, &changes, KeyRef::Known(id)).await?;
        Ok(at)
    }

    /// The values of a write of an item of `c` that needs `privilege`: `sent` with the owner `back` and the caller's presets. The targets that
    /// a field which holds a key writes are planned here, before the item, because it needs their keys (a one-to-one with an item to
    /// make or change): the values have each of those keys (a stand-in for one not made yet), and the fields come back with the
    /// keys that the item's row takes, the owner's too.
    async fn plan_before(
        &self,
        b: &mut Batch,
        (c, privilege): (&Collection, &str),
        sent: &serde_json::Map<String, Value>,
        back: Option<(&Field, KeyRef)>,
    ) -> ApiResult<(Filled, Vec<(Field, KeyRef)>)> {
        let obj = with_back(sent, back);
        let checked = checked_write(&b.access, c, &b.caller, privilege, &obj, b.now);
        // `check_keys` has checked what was sent, so what is refused here is the link back to the owner.
        let mut filled = unnamed(checked)?;
        let mut held = vec![];
        for f in c.fields.iter().filter(|f| f.has_column()) {
            let (Some(kind), Some(value)) =
                (relations::of(f), filled.values.get(&f.field).cloned())
            else {
                continue;
            };
            let (Phase::BeforeParent, Value::Object(_), Some(target)) =
                (kind.phase(), &value, f.related_collection.as_deref())
            else {
                continue;
            };
            let n = nested_of(f, &value)?;
            let key = match n.update.first() {
                Some(u) => {
                    let id = related_key(&c.collection, f, &u["id"])?;
                    let change = vec![(id, u)];
                    self.plan_nested_updates(b, target, change, None).await?;
                    KeyRef::Known(id)
                }
                None => match n.create.first() {
                    Some(item) => {
                        let to = (f.field.as_str(), target);
                        KeyRef::Made(self.plan_nested_create(b, to, item, None).await?)
                    }
                    None => continue,
                },
            };
            filled.values.insert(f.field.clone(), key.value_in(f));
            held.push((f.clone(), key));
        }
        held.extend(back.map(|(f, key)| (f.clone(), key)));
        Ok((filled, held))
    }

    /// Plan what each field with no column that the payload names asks for (`owner`: the item that holds the fields).
    async fn plan_fields(
        &self,
        b: &mut Batch,
        c: &Collection,
        changes: &[LinkChange<'_>],
        owner: KeyRef,
    ) -> ApiResult<()> {
        for ch in changes {
            self.plan_links(b, &c.collection, ch, owner).await?;
        }
        Ok(())
    }

    /// Run the planned writes in one transaction, then tell the cache and the subscribers. Returns the key each made.
    pub(super) async fn run_batch(&self, mut b: Batch) -> ApiResult<Vec<Key>> {
        self.check_links(&mut b).await?;
        let ids = match self.items.apply(&b.caller, &b.writes).await {
            Ok(ids) => ids,
            Err(failed) => return Err(self.refused_in_batch(&b, failed).await),
        };
        self.written().await;
        for (w, id) in b.writes.iter().zip(&ids) {
            self.announce(item_event(w.change.event(), &w.collection, *id, &b.caller));
        }
        Ok(ids)
    }
}
