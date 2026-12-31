//! Every index has the name that its collection and its fields give it (issue #1857), so the key that a rename frees is free for the indexes
//! of a new collection or field too. A rename gives the names again in its own transaction. An index renamed by an older Headla kept
//! its old name, which another one may need now: a start gives those their own, and a rename does it for all collections.

use crate::repositories::shared::rows::RunIn;
use crate::{commit_all, db_err, ddl, Db, Tx};
use headla_core::model::index::index_name;
use headla_core::{ApiResult, Audit, Caller};
use sqlx::PgExecutor;

/// An index whose name is not the one its fields give it.
struct Stale {
    collection: String,
    name: String,
    own: String,
}

/// The indexes with a name that is not their own.
async fn stale(on: impl PgExecutor<'_>) -> ApiResult<Vec<Stale>> {
    let all: Vec<(String, String, Vec<String>)> = sqlx::query_as(
        "SELECT collection, name, fields FROM headla_indexes ORDER BY collection, name",
    )
    .fetch_all(on)
    .await
    .map_err(|e| db_err(e, false))?;
    let with_own = all.into_iter().map(|(collection, name, fields)| Stale {
        own: index_name(&collection, &fields),
        collection,
        name,
    });
    Ok(with_own.filter(|i| i.own != i.name).collect())
}

/// The index `old` of `coll` is called `new`, in PostgreSQL and in the row that records it.
async fn call(tx: &mut Tx, coll: &str, old: &str, new: &str) -> ApiResult<()> {
    let renamed = ddl::run(tx, ddl::rename_index(old, new)).await;
    renamed.map_err(|e| db_err(e, true))?;
    sqlx::query("UPDATE headla_indexes SET name = $3 WHERE collection = $1 AND name = $2")
        .bind(coll)
        .bind(old)
        .bind(new)
        .run_in(tx)
        .await
}

/// Give every index of the project its own name; answers `collection.name` of those that got another one. The own name of one can be the
/// name another still has, so all of them first get a name that no collection can have.
pub(crate) async fn name_again(tx: &mut Tx) -> ApiResult<Vec<String>> {
    let stale = stale(&mut **tx).await?;
    let between = |n: usize| format!("headla_renamed_{n}");
    for (n, i) in stale.iter().enumerate() {
        call(tx, &i.collection, &i.name, &between(n)).await?;
    }
    for (n, i) in stale.iter().enumerate() {
        call(tx, &i.collection, &between(n), &i.own).await?;
    }
    let named = |i: Stale| format!("{}.{}", i.collection, i.own);
    Ok(stale.into_iter().map(named).collect())
}

/// At a start: the indexes that an older Headla left with the name from before a rename get their own. When PostgreSQL refuses, it is
/// logged and left for the next rename or start: the indexes work under any name, so it never stops the start.
pub(crate) async fn repair(db: &Db) {
    if let Err(e) = repair_all(db).await {
        tracing::warn!(error = %e, "could not give the indexes their own names");
    }
}

/// Name the indexes and write an activity entry for each. The turn of a change of the model is taken only when there is something to do.
async fn repair_all(db: &Db) -> ApiResult<()> {
    if stale(&db.pool).await?.is_empty() {
        return Ok(());
    }
    let mut tx = db.begin_model_change().await?;
    let named = name_again(&mut tx).await?;
    let system = Caller::system(None);
    let audits: Vec<Audit> = named
        .iter()
        .map(|n| Audit::new(&system, "update", "indexes", n))
        .collect();
    commit_all(tx, &audits).await?;
    tracing::info!(indexes = ?named, "indexes have their own names now");
    Ok(())
}
