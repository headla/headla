//! The sequence that numbers the items of a collection with number keys: a key that is given moves it up to that key (issue #1851).
//! It never moves down, so a key is never given out twice, also after the items with the largest keys are deleted.

use crate::{db_err, ddl};
use headla_core::*;
use sqlx::PgConnection;

/// One move of the sequence of a collection at a time: without it, a request with a smaller key could set the sequence back after one with
/// a larger key had read it too. The locks and the role of the request come back with [`DONE`].
const BEGIN: &str = "SAVEPOINT headla_counter; RESET ROLE";
const ONE_MOVE: &str =
    "SELECT pg_advisory_xact_lock(hashtext('headla_counter:' || current_schema() || ':' || $1))";

/// Move the sequence of table `$1` to the key `$2` (as text), unless it is there or past it. PostgreSQL has no "set to the larger": `nextval` only counts up and
/// `setval` also goes down. An item without a given key takes its number without the lock, so a near key is reached by counting, which can
/// not go back whatever happens beside it. Only for a key more than 1,000 ahead is the sequence set: in one statement right after it is
/// read, in which time nobody makes a thousand items.
const MOVE_UP: &str = "
    WITH seq AS MATERIALIZED (SELECT pg_get_serial_sequence($1, 'id')::regclass AS id),
         stands AS MATERIALIZED (SELECT id, $2::text::bigint AS key, coalesce(pg_sequence_last_value(id), 0) AS at FROM seq)
    SELECT CASE WHEN at >= key THEN at
                WHEN key - at <= 1000 THEN (
                    SELECT max(n) FROM (SELECT nextval(id) AS n FROM generate_series(1, key - at)) AS steps)
                ELSE setval(id, key) END
    FROM stands";

/// Going back to the savepoint gives the lock back at once, so a request that is still open keeps no other waiting. The sequence stays
/// where it is: no rollback moves one.
const DONE: &str = "ROLLBACK TO SAVEPOINT headla_counter; RELEASE SAVEPOINT headla_counter";

/// Move the sequence of `coll` up to `key`, as the connection user; the role of the request is the same afterwards.
pub(super) async fn move_up_to(tx: &mut PgConnection, coll: &str, key: Key) -> ApiResult<()> {
    let table = ddl::ident(coll);
    let moved = async {
        sqlx::raw_sql(BEGIN).execute(&mut *tx).await?;
        let lock = sqlx::query(ONE_MOVE).bind(&table);
        lock.execute(&mut *tx).await?;
        let to = sqlx::query(MOVE_UP).bind(&table).bind(key.to_string());
        to.execute(&mut *tx).await?;
        sqlx::raw_sql(DONE).execute(&mut *tx).await
    };
    moved.await.map(|_| ()).map_err(|e| db_err(e, true))
}
