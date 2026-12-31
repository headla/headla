//! Applying row-level security: secure a table, drop and rebuild every policy.

use super::{policy_statements, REQUEST_ROLES};
use crate::repositories::model::snapshot::read_snapshot;
use crate::{db_err, ddl, Db};
use headla_core::*;
use sqlx::{Connection, PgConnection, PgPool};
use tracing::Instrument;

async fn exec(conn: &mut PgConnection, statement: String) -> ApiResult<()> {
    ddl::run(conn, statement).await.map_err(|e| db_err(e, true))
}

/// The statements that secure a new collection table: row-level security on, and the request roles may reach it (the
/// grant on its id sequence follows, which only the database knows the name of).
pub fn secure_table_sql(table: &str) -> Vec<String> {
    vec![
        ddl::enable_rls(table),
        ddl::grant_table(table, &REQUEST_ROLES),
    ]
}

/// Turn on RLS for a collection table and let the request roles reach it
/// (rows are still filtered by the policies).
pub async fn secure_table(conn: &mut PgConnection, table: &str) -> ApiResult<()> {
    for statement in secure_table_sql(table) {
        exec(conn, statement).await?;
    }
    let seq: Option<(String, String)> = sqlx::query_as(
        "SELECT n.nspname::text, c.relname::text FROM pg_class c
         JOIN pg_namespace n ON n.oid = c.relnamespace
         WHERE c.oid = pg_get_serial_sequence($1, 'id')::regclass",
    )
    .bind(ddl::ident(table))
    .fetch_optional(&mut *conn)
    .await
    .map_err(|e| db_err(e, true))?;
    if let Some((schema, seq)) = seq {
        exec(conn, ddl::grant_sequence(&schema, &seq, &REQUEST_ROLES)).await?;
    }
    Ok(())
}

/// One change of every policy of a project at a time (issue #501): two at once each made the policies the other one had just made
/// ("already exists") or waited for each other's tables ("deadlock detected"). The lock belongs to the schema of the project.
const ONE_REBUILD: &str =
    "SELECT pg_advisory_xact_lock(hashtext('headla_policies:' || current_schema()))";

/// The same lock, held until the connection ends or gives it back: `sync_policies` waits for it before its transaction starts.
const ONE_REBUILD_SESSION: &str =
    "SELECT pg_advisory_lock(hashtext('headla_policies:' || current_schema()))";

/// Gives `ONE_REBUILD_SESSION` back.
const REBUILD_DONE: &str =
    "SELECT pg_advisory_unlock(hashtext('headla_policies:' || current_schema()))";

/// Wait for a change of every policy that is under way, and keep others waiting until the transaction ends. A transaction that also
/// changes tables or permissions begins with it (`Db::begin_in_turn`): a rebuild holds this lock while it waits for a table.
pub(super) async fn one_rebuild(conn: &mut PgConnection) -> ApiResult<()> {
    let locked = sqlx::query(ONE_REBUILD).execute(conn).await;
    locked.map(|_| ()).map_err(|e| db_err(e, true))
}

/// Remove every generated policy in the current schema (before dropping columns or rebuilding).
pub async fn drop_policies(conn: &mut PgConnection) -> ApiResult<()> {
    one_rebuild(conn).await?;
    drop_policies_of(conn, None)
        .await
        .map_err(|e| db_err(e, true))
}

/// Remove the generated policies of `tables` (of every table in the current schema when `None`).
async fn drop_policies_of(
    conn: &mut PgConnection,
    tables: Option<&[String]>,
) -> Result<(), sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT tablename::text, policyname::text FROM pg_policies
         WHERE schemaname = current_schema() AND (policyname LIKE 'hp\\_%' OR policyname LIKE 'hd\\_%')
           AND ($1::text[] IS NULL OR tablename = ANY($1))",
    )
    .bind(tables)
    .fetch_all(&mut *conn)
    .await?;
    for (table, name) in rows {
        ddl::run(conn, ddl::drop_policy(&name, &table)).await?;
    }
    Ok(())
}

/// The query of `tables_to_lock`, from what PostgreSQL keeps in its catalog. `policy_reads` holds which table has a policy that reads
/// which other one, `readers` the tables with a policy that reads a column, and `reached` what a request on each table locks: the table,
/// the tables its policies read, those the policies of these read, and so on. Tables that reach two or more of the readers and `$1` are
/// listed. When the policies of one table lead to another one and not back, the first reaches everything the second does and itself, so
/// more tables: the one that reaches most comes first. Tables that lead to each other reach the same tables: by name.
const TABLES_TO_LOCK: &str = "WITH RECURSIVE policy_reads AS (
       SELECT DISTINCT p.polrelid AS reader, d.refobjid AS read FROM pg_depend d JOIN pg_policy p ON p.oid = d.objid
       WHERE d.classid = 'pg_policy'::regclass AND d.refclassid = 'pg_class'::regclass),
     readers AS (
       SELECT DISTINCT p.polrelid AS oid FROM pg_depend d
       JOIN pg_policy p ON p.oid = d.objid
       JOIN pg_attribute a ON a.attrelid = d.refobjid AND a.attnum = d.refobjsubid
       WHERE d.classid = 'pg_policy'::regclass AND d.refclassid = 'pg_class'::regclass
         AND d.refobjid = to_regclass($1) AND a.attname = ANY($2::text[])),
     changed AS (SELECT oid FROM readers UNION SELECT to_regclass($1)::oid),
     reached AS (
       SELECT reader, reader AS read FROM policy_reads
       UNION SELECT r.reader, p.read FROM reached r JOIN policy_reads p ON p.reader = r.read)
     SELECT t.relname::text, t.oid IN (SELECT oid FROM readers) FROM reached r JOIN pg_class t ON t.oid = r.reader
     GROUP BY t.oid, t.relname
     HAVING t.oid IN (SELECT oid FROM readers) OR count(*) FILTER (WHERE r.read IN (SELECT oid FROM changed)) > 1
     ORDER BY count(*) DESC, t.relname";

/// The tables to lock before `table`, each with whether one of its policies reads one of the `columns` of `table`: those tables, and the
/// ones whose policies lead to two or more of them and `table`. Each comes before the other ones its policies read, directly or through
/// the policies of the tables they read. `table` itself can be among them.
async fn tables_to_lock(
    conn: &mut PgConnection,
    table: &str,
    columns: &[String],
) -> Result<Vec<(String, bool)>, sqlx::Error> {
    sqlx::query_as(TABLES_TO_LOCK)
        .bind(ddl::ident(table))
        .bind(columns)
        .fetch_all(conn)
        .await
}

/// How often the tables to lock are looked up: each further time needs a policy made or dropped between the look-up and the lock.
const LOOK_UPS: usize = 5;

/// Lock the tables with a policy that reads one of the `columns` of `table`, those whose policies lead to two or more of the locked
/// tables, and then `table`. A request that reads one table locks it first and then the tables its policies read. It waits for that table
/// while it holds none of the others, or holds it while the conversion has none of the others yet, or needs only one of the locked tables:
/// the two never wait for each other. There is no such order for tables whose policies read each other, directly or through other tables,
/// nor for a request that reads several tables by itself; there PostgreSQL can end one side, and the caller tries again. The list is read
/// again under the locks, where no other connection can make a policy that reads `table`; when it or its order changed, the locks are
/// given back and taken again for the new list. Returns the tables with a policy that reads one of the `columns`.
async fn lock_readers(
    conn: &mut PgConnection,
    table: &str,
    columns: &[String],
) -> Result<Vec<String>, sqlx::Error> {
    for _ in 0..LOOK_UPS {
        // A savepoint: going back to it gives the locks back.
        let mut locks = conn.begin().await?;
        let tables = tables_to_lock(&mut locks, table, columns).await?;
        for (name, _) in tables.iter().filter(|(name, _)| name != table) {
            ddl::run(&mut locks, ddl::lock_table(name)).await?;
        }
        ddl::run(&mut locks, ddl::lock_table(table)).await?;
        if tables_to_lock(&mut locks, table, columns).await? == tables {
            locks.commit().await?;
            let readers = tables.into_iter().filter(|(_, reads)| *reads);
            return Ok(readers.map(|(name, _)| name).collect());
        }
        locks.rollback().await?;
    }
    Err(sqlx::Error::Protocol(format!(
        "the policies that read \"{table}\" kept changing"
    )))
}

/// Lock `table`, the tables that have a policy reading its `columns` and those whose policies lead to two or more of these (see
/// `lock_readers`), and drop the generated policies of the tables that read the columns: PostgreSQL does not change the type of a column
/// a policy reads. Returns the tables without their policies for `remake_policies`; a table that is not locked stays in use. Call it
/// first in a transaction, which holds no other lock then. The error is the one of PostgreSQL, so the caller can try a deadlock again.
pub(crate) async fn drop_policies_reading(
    conn: &mut PgConnection,
    table: &str,
    columns: &[String],
) -> Result<Vec<String>, sqlx::Error> {
    let readers = lock_readers(conn, table, columns).await?;
    drop_policies_of(conn, Some(&readers)).await?;
    Ok(readers)
}

/// Make the policies of `tables` again, dropped by `drop_policies_reading` on this connection. Load `snap` after that call: a grant
/// another instance took away before the lock is then missing in it, and one taken away later waits for the lock to change the policies.
pub(crate) async fn remake_policies(
    conn: &mut PgConnection,
    snap: &Snapshot,
    tables: &[String],
) -> Result<(), sqlx::Error> {
    share_auth_functions(conn).await?;
    for table in tables {
        create_policies(conn, snap, table).await?;
    }
    Ok(())
}

async fn share_auth_functions(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    sqlx::query(super::SHARE_AUTH_FUNCTIONS)
        .execute(conn)
        .await
        .map(|_| ())
}

/// Create the policies of one table; returns the row policies that were skipped.
async fn create_policies(
    conn: &mut PgConnection,
    snap: &Snapshot,
    table: &str,
) -> Result<Vec<String>, sqlx::Error> {
    let (statements, problems) = policy_statements(snap, table);
    for statement in statements {
        ddl::run(conn, statement).await?;
    }
    Ok(problems)
}

/// Drop every generated policy and make them again from `snap`, on this connection (so inside the transaction of a change).
/// Returns the row policies that were skipped.
/// Waits while a project start rewrites the shared `auth` functions the policies name (see `auth_lock.rs`).
pub async fn rebuild(conn: &mut PgConnection, snap: &Snapshot) -> ApiResult<Vec<String>> {
    let failed = |e| db_err(e, true);
    share_auth_functions(conn).await.map_err(failed)?;
    drop_policies(conn).await?;
    let mut problems = vec![];
    for c in &snap.collections {
        secure_table(conn, &c.collection).await?;
        let skipped = create_policies(conn, snap, &c.collection).await;
        problems.append(&mut skipped.map_err(failed)?);
    }
    Ok(problems)
}

impl Db {
    /// Rebuild every table's policies from the grants and row policies.
    /// Returns the row policies that were skipped.
    ///
    /// One rebuild runs at a time, and it reads the grants when its turn comes (issue #501). Read before, they could be older than the
    /// ones another rebuild had just used, and a right taken away in between came back. Those of this process share one connection and their
    /// work ([`super::Rebuilds`], issue #1680).
    ///
    /// It is a task of its own: the change it follows is saved already, so a right that was taken away has to go from the policies too. A task
    /// does not belong to the request, so it has no time limit, however long a table is in use, and once asked for it goes on when the client
    /// has gone away. That it is asked for at all after a save is up to the services, whose save and rebuild are one task (issue #1844).
    pub async fn sync_policies(&self) -> ApiResult<Vec<String>> {
        let db = self.clone();
        let task = async move { db.rebuilds.share(|| rebuild_alone(&db.pool)).await };
        let done = tokio::spawn(task.in_current_span()).await;
        done.map_err(|e| ApiError::internal(e.to_string()))?
    }
}

/// Rebuild every policy on a connection of its own.
async fn rebuild_alone(pool: &PgPool) -> ApiResult<Vec<String>> {
    let mut conn = pool.acquire().await.map_err(|e| db_err(e, true))?;
    // The lock ends with the connection, whatever stops this rebuild.
    conn.close_on_drop();
    let done = rebuild_in_turn(&mut conn).await;
    // Given back before this returns: the connection is closed by a task of its own, which runs only when the caller lets it, and
    // another process would wait until then (issue #1620). When this fails the connection is gone, and the lock with it.
    let _ = sqlx::query(REBUILD_DONE).execute(&mut *conn).await;
    done
}

/// Wait for the turn and rebuild every policy; the turn stays taken until the caller gives it back or `conn` is closed.
async fn rebuild_in_turn(conn: &mut PgConnection) -> ApiResult<Vec<String>> {
    let failed = |e| db_err(e, true);
    let locked = sqlx::query(ONE_REBUILD_SESSION).execute(&mut *conn).await;
    locked.map_err(failed)?;
    // The grants of one moment, the first one after the lock.
    let begin = "BEGIN ISOLATION LEVEL REPEATABLE READ";
    let mut tx = conn.begin_with(begin).await.map_err(failed)?;
    let snap = read_snapshot(&mut tx).await?;
    let problems = rebuild(&mut tx, &snap).await?;
    tx.commit().await.map_err(failed)?;
    Ok(problems)
}
