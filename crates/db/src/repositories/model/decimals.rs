//! The columns of decimal fields made before decimals were exact (issue #266): `double precision` then, `numeric` now (issue #253). A start
//! changes them, under the setup lock and before the project is used, so no field is left with a column that rounds its values. The values
//! go through their text, which is the shortest decimal that reads back the same (19.99, never 19.98999999999999843681).
//!
//! Each collection is one transaction: the policies that read the columns are dropped with the others of their tables (PostgreSQL does
//! not change the type of a column a policy reads, and the policy of one table may read another), all its columns change in one rewrite
//! of the table, those policies are made again and each field gets its activity entry. Only these tables are locked meanwhile, and those
//! whose policies lead to two or more of them (issue #1125), in the order a request locks them: another instance of the project goes on
//! with every other collection. PostgreSQL makes the indexes and unique constraints on the columns again itself, with their names.

use crate::{commit_all, db_err, ddl, rls, Db};
use headla_core::{ApiError, ApiResult, Audit, Caller};

/// The collections with fields of the types `$1` whose column is still `double precision`, and those fields. It reads the catalog of this
/// schema only.
const INEXACT: &str = "SELECT f.collection, array_agg(f.field ORDER BY f.field) FROM headla_fields f \
     JOIN pg_class t ON t.relname = f.collection AND t.relnamespace = (SELECT oid FROM pg_namespace WHERE nspname = current_schema()) \
     JOIN pg_attribute a ON a.attrelid = t.oid AND a.attname = f.field \
     WHERE f.type = ANY($1::text[]) AND a.atttypid = 'double precision'::regtype \
     GROUP BY f.collection ORDER BY f.collection";

/// Make every `double precision` column of a decimal field `numeric`. A collection PostgreSQL refuses to change (a view of the
/// database's owner reads the column) is logged and left as it was, still readable, for the next start; it never stops the start.
pub(crate) async fn make_exact(db: &Db) {
    if let Err(e) = convert_all(db).await {
        tracing::warn!(error = %e, "could not look for decimal fields with inexact columns");
    }
}

async fn convert_all(db: &Db) -> ApiResult<()> {
    let inexact: Vec<(String, Vec<String>)> = sqlx::query_as(INEXACT)
        .bind(crate::query::types::exact_names())
        .fetch_all(&db.pool)
        .await
        .map_err(|e| db_err(e, false))?;
    for (coll, fields) in inexact {
        match convert_again(db, &coll, &fields).await {
            Ok(()) => {
                tracing::info!(collection = %coll, ?fields, "decimal columns are exact now")
            }
            Err(e) => {
                tracing::warn!(collection = %coll, ?fields, error = %e, "could not make decimal columns exact; they keep working as they were")
            }
        }
    }
    Ok(())
}

/// Why a conversion stopped: an error of PostgreSQL as it came, so a deadlock is still known by its code, or one of a shared step.
#[derive(Debug, thiserror::Error)]
enum Stopped {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Step(#[from] ApiError),
}

/// `convert`, tried again a few times when PostgreSQL ended it for a deadlock with another instance: the next start may be far away.
async fn convert_again(db: &Db, coll: &str, fields: &[String]) -> Result<(), Stopped> {
    let mut attempt = 0;
    loop {
        match convert(db, coll, fields).await {
            Err(Stopped::Database(e)) => {
                attempt = rls::after_failure(e, attempt)?;
                rls::pause(attempt).await;
            }
            done => return done,
        }
    }
}

/// Change the columns `fields` of the table `coll`, all or none.
async fn convert(db: &Db, coll: &str, fields: &[String]) -> Result<(), Stopped> {
    let mut tx = db.begin().await?;
    let readers = rls::drop_policies_reading(&mut tx, coll, fields).await?;
    ddl::run(&mut tx, ddl::floats_to_numeric(coll, fields)).await?;
    // Read here, under the locks, and not once for all collections: what another instance changed since then is in it.
    let snap = db.load_snapshot().await?;
    rls::remake_policies(&mut tx, &snap, &readers).await?;
    let system = Caller::system(None);
    let audits: Vec<Audit> = fields
        .iter()
        .map(|f| Audit::new(&system, "update", "fields", format!("{coll}.{f}")))
        .collect();
    Ok(commit_all(tx, &audits).await?)
}
