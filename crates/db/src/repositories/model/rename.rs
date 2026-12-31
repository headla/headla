//! Renaming a key, in the transaction of the caller (issue #2): `ALTER TABLE … RENAME` or `RENAME COLUMN`, the names of the
//! indexes (a constraint keeps its name: it is found by its table and column, issue #1857), every system row that names the key (the collection and its fields, relations, grants and
//! the columns they list, row policies and the keys in their conditions, the title field, the drafts and the scheduled changes that hold
//! a field, and the old keys that still work), the alias that keeps the old key working, and the policies of every table made again
//! from the data model as it is after. If any step fails the transaction is dropped and nothing has
//! changed.

use super::snapshot::read_snapshot;
use crate::repositories::shared::rows::RunIn;
use crate::{db_err, ddl, rls, Tx};
use headla_core::model::rename::{apply, policies_changed, Change};
use headla_core::model::AliasKind;
use headla_core::{ApiError, ApiResult, RowPolicy, Snapshot};
use sqlx::query;

async fn exec(tx: &mut Tx, statement: String) -> ApiResult<()> {
    ddl::run(tx, statement).await.map_err(|e| db_err(e, true))
}

/// Run a statement with these two texts (and a third when it has one).
async fn set(tx: &mut Tx, sql: &'static str, args: &[&str]) -> ApiResult<()> {
    let mut q = query(sql);
    for a in args {
        q = q.bind(*a);
    }
    q.execute(&mut **tx)
        .await
        .map(|_| ())
        .map_err(|e| db_err(e, true))
}

/// Does the field have a column? (A one-to-many, many-to-many and the other side of a one-to-one do not.)
async fn has_column(tx: &mut Tx, coll: &str, field: &str) -> ApiResult<bool> {
    let none: Option<bool> = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM headla_relations r
                            WHERE r.from_collection = $1 AND r.from_field = $2 AND r.related_field IS NOT NULL)
         FROM headla_fields WHERE collection = $1 AND field = $2",
    )
    .bind(coll)
    .bind(field)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| db_err(e, false))?;
    Ok(none.unwrap_or(true))
}

async fn collection(tx: &mut Tx, old: &str, new: &str) -> ApiResult<()> {
    // A key from before #1857 can be longer than the name of its table, which then may have the new key already (issue #1925).
    if !ddl::same_name(old, new) {
        let (old, new) = (ddl::ident(old), ddl::ident(new));
        exec(tx, format!("ALTER TABLE {old} RENAME TO {new}")).await?;
    }
    // The fields, the relations that start here and the row policies follow the collection by themselves (ON UPDATE CASCADE).
    for sql in [
        "UPDATE headla_collections SET collection = $2 WHERE collection = $1",
        "UPDATE headla_relations SET to_collection = $2 WHERE to_collection = $1",
        "UPDATE headla_relations SET junction_collection = $2 WHERE junction_collection = $1",
        "UPDATE headla_grants SET collection = $2 WHERE collection = $1",
        "UPDATE headla_aliases SET new_key = $2 WHERE kind = 'collection' AND new_key = $1",
        "UPDATE headla_aliases SET collection = $2 WHERE kind = 'field' AND collection = $1",
    ] {
        set(tx, sql, &[old, new]).await?;
    }
    super::index_names::name_again(tx).await.map(|_| ())
}

async fn field(tx: &mut Tx, coll: &str, (old, new): (&str, &str)) -> ApiResult<()> {
    if !ddl::same_name(old, new) && has_column(tx, coll, old).await? {
        exec(
            tx,
            format!(
                "ALTER TABLE {} RENAME COLUMN {} TO {}",
                ddl::ident(coll),
                ddl::ident(old),
                ddl::ident(new)
            ),
        )
        .await?;
    }
    super::indexes::rename_field(tx, coll, (old, new)).await?;
    for sql in [
        "UPDATE headla_fields SET field = $3 WHERE collection = $1 AND field = $2",
        "UPDATE headla_collections SET title_field = $3 WHERE collection = $1 AND title_field = $2",
        "UPDATE headla_relations SET related_field = $3 WHERE related_field = $2
           AND ((junction_collection IS NULL AND to_collection = $1) OR junction_collection = $1)",
        "UPDATE headla_relations SET junction_field = $3 WHERE junction_field = $2 AND junction_collection = $1",
        "UPDATE headla_grants SET columns = array_replace(columns, $2, $3) WHERE collection = $1 AND columns IS NOT NULL",
        "UPDATE headla_grants SET presets = (presets - $2::text) || jsonb_build_object($3::text, presets -> $2::text)
           WHERE collection = $1 AND presets ? $2::text",
        "UPDATE headla_aliases SET new_key = $3 WHERE kind = 'field' AND collection = $1 AND new_key = $2",
    ] {
        set(tx, sql, &[coll, old, new]).await?;
    }
    waiting_changes(tx, coll, (old, new)).await
}

/// The changes to items that wait to be written, and which of their fields presets filled in: the drafts and the schedules that have
/// not run (issue #1358). A schedule that is over keeps the key it was set with, but the fields that the reason of a failure speaks of are
/// renamed: they say who may read it (issue #1568).
async fn waiting_changes(tx: &mut Tx, coll: &str, (old, new): (&str, &str)) -> ApiResult<()> {
    for sql in [
        "UPDATE headla_drafts SET data = (data - $2::text) || jsonb_build_object($3::text, data -> $2::text),
                                  presets = array_replace(presets, $2, $3)
           WHERE collection = $1 AND data ? $2::text",
        "UPDATE headla_schedules SET changes = (changes - $2::text) || jsonb_build_object($3::text, changes -> $2::text),
                                     presets = array_replace(presets, $2, $3)
           WHERE collection = $1 AND state = 'pending' AND changes ? $2::text",
        "UPDATE headla_schedules SET error_fields = array_replace(error_fields, $2, $3) WHERE collection = $1 AND $2 = ANY(error_fields)",
    ] {
        set(tx, sql, &[coll, old, new]).await?;
    }
    Ok(())
}

/// The conditions of the row policies the rename rewrites.
async fn policies(tx: &mut Tx, changed: &[RowPolicy]) -> ApiResult<()> {
    for p in changed {
        query("UPDATE headla_row_policies SET using_expr = $2, check_expr = $3 WHERE id = $1")
            .bind(p.id)
            .bind(&p.using_expr)
            .bind(&p.check_expr)
            .run_in(tx)
            .await?;
    }
    Ok(())
}

/// The alias that keeps the old key working until `until` (seconds since 1970), and the aliases that have ended gone. The alias is
/// made at the time `after` gives it (issue #739): one clock, the one `Deprecation` reports.
async fn alias(
    tx: &mut Tx,
    change: &Change,
    after: &Snapshot,
    until: Option<i64>,
) -> ApiResult<()> {
    let (kind, coll, (old, new)) = match change {
        Change::Collection { old, new } => ("collection", "", (old.as_str(), new.as_str())),
        Change::Field {
            collection,
            old,
            new,
        } => ("field", collection.as_str(), (old.as_str(), new.as_str())),
    };
    // The aliases that have ended go, and so does the one that stood for the key taken back.
    query("DELETE FROM headla_aliases WHERE expires_at <= now() OR (kind = $1 AND collection = $2 AND old_key = $3)")
        .bind(kind)
        .bind(coll)
        .bind(new)
        .run_in(tx)
        .await?;
    let Some(until) = until else {
        return Ok(());
    };
    let created = made_at(after, change)?;
    query(
        "INSERT INTO headla_aliases (kind, collection, old_key, new_key, expires_at, created_at)
           VALUES ($1, $2, $3, $4, to_timestamp($5), to_timestamp($6))",
    )
    .bind(kind)
    .bind(coll)
    .bind(old)
    .bind(new)
    .bind(until as f64)
    .bind(created as f64)
    .run_in(tx)
    .await
}

/// When `after` says the alias of the old key to the new one was made; a data model without that alias is refused.
fn made_at(after: &Snapshot, change: &Change) -> ApiResult<i64> {
    let (kind, coll) = match change {
        Change::Collection { .. } => (AliasKind::Collection, ""),
        Change::Field { collection, .. } => (AliasKind::Field, collection.as_str()),
    };
    let (old, new) = change.keys();
    after
        .aliases
        .iter()
        .find(|a| a.kind == kind && a.collection == coll && a.old_key == old && a.new_key == new)
        .map(|a| a.created)
        .ok_or_else(|| {
            ApiError::internal("the data model after the rename has no alias for the old key")
        })
}

/// Make the change in a transaction that has its turn (`Db::begin_model_change`). `after` is the data model the caller expects, which
/// says when the alias was made, `until` when the old key stops working (None: at once). The row policies it rewrites and the policies of
/// every table come from what the database holds now, and every write of them waits for the same turn: a right taken away while the rename
/// waited, for its turn or for the table, does not come back (issue #501).
pub(crate) async fn run(
    tx: &mut Tx,
    change: &Change,
    after: &Snapshot,
    until: Option<i64>,
) -> ApiResult<()> {
    let now = read_snapshot(tx).await?;
    let changed = policies_changed(&now, &apply(&now, change, None, 0));
    match change {
        Change::Collection { old, new } => collection(tx, old, new).await?,
        Change::Field {
            collection,
            old,
            new,
        } => field(tx, collection, (old, new)).await?,
    }
    policies(tx, &changed).await?;
    alias(tx, change, after, until).await?;
    let renamed = read_snapshot(tx).await?;
    rls::rebuild(tx, &renamed).await.map(|_| ())
}

#[cfg(test)]
#[path = "rename_tests.rs"]
mod tests;
