//! A batch of item writes in one transaction as the caller (an item and what its relation fields create, link or
//! unlink): row-level security decides each write, one of them failing undoes all of them, and each leaves its
//! activity entry in the same commit.

use super::history::Logged;
use crate::tx::{record_as, Tx};
use crate::{commit_all, Db};
use headla_core::*;

/// The row of a write with the keys of the earlier writes it refers to filled in.
fn resolved(w: &Write, made: &[Key]) -> ApiResult<Row> {
    let mut row = w.row.clone();
    for (field, at) in &w.refs {
        let key = KeyRef::Made(*at).key(made)?;
        row.push((field.clone(), ColumnValue::Value(key.to_value().into())));
    }
    Ok(row)
}

/// Run the writes in order; returns the key each made or changed. A write that fails is named by its index, so the
/// service can say why as that write on its own would (issue #734).
pub(super) async fn run(db: &Db, caller: &Caller, writes: &[Write]) -> Result<Vec<Key>, Failed> {
    let mut tx = db.request_tx(caller).await?;
    let mut logged = Logged::by(caller);
    let mut made: Vec<Key> = Vec::with_capacity(writes.len());
    for (at, w) in writes.iter().enumerate() {
        let (id, audit) = one(&mut tx, &mut logged, w, &made)
            .await
            .map_err(|e| Failed::at(at, e))?;
        record_as(&mut tx, caller, &audit).await?;
        made.push(id);
    }
    commit_all(tx, &[]).await?;
    Ok(made)
}

/// One write of the batch; returns the key it made or changed, and its activity entry.
async fn one(
    tx: &mut Tx,
    logged: &mut Logged<'_>,
    w: &Write,
    made: &[Key],
) -> ApiResult<(Key, Audit)> {
    let coll = w.collection.as_str();
    let mut row = resolved(w, made)?;
    let mut audit = w.audit.clone();
    let missing = || ApiError::not_found("Item not found.");
    let id = match &w.change {
        Change::Insert(explicit) => {
            if let Some(recalc) = &w.recalc {
                row = recalc.row(None, &row)?;
            }
            logged
                .insert(tx, (coll, &row), *explicit, &mut audit)
                .await?
        }
        Change::Update(row_key) => {
            let id = row_key.key(made)?;
            if let Some(recalc) = &w.recalc {
                // Read under a lock in this transaction. The recalculation reads the columns the write holds already (`row`), and its
                // answer is the whole row, as for a new item.
                let stored = logged.locked(tx, coll, id).await?.ok_or_else(missing)?;
                row = recalc.row(Some(&stored), &row)?;
            }
            if !logged.update(tx, (coll, &row), id, &mut audit).await? {
                return Err(missing());
            }
            id
        }
        Change::Delete(row_key) => {
            let id = row_key.key(made)?;
            if !logged.delete(tx, coll, id, &mut audit).await? {
                return Err(missing());
            }
            id
        }
    };
    audit.item.get_or_insert_with(|| id.to_string());
    Ok((id, audit))
}
