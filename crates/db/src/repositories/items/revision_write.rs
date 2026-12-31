//! A revision is written in the transaction of the change it records (`keep`, called when the change commits), so there is one if and only if the
//! change committed. An item that goes takes its revisions, its draft and its schedules with it, whatever way it goes: triggers of the
//! database forget them (issue #1852), so an item that a cascade deletes leaves nothing for a new one with its key. A change that makes the
//! draft live takes the draft, and one that was scheduled ends its schedule.

use super::revisions::read;
use super::write::keep_there;
use crate::repositories::shared::rows::JsonQuery;
use crate::tx::Tx;
use crate::{db_err, ddl, Db};
use headla_core::items::revisions::{
    Failure, Schedule, DRAFT_CHANGED, SCHEDULE_OVER, UNTOLD_REASON,
};
use headla_core::*;
use serde_json::Value;
use sqlx::{Connection, PgConnection};

/// The row that a statement with `RETURNING` wrote for `item`, which is there when it is written (issue #1882): a delete at the same moment
/// was first, and nothing is written, or waits, and its trigger then forgets the row too.
pub(super) async fn written<T: serde::de::DeserializeOwned>(
    db: &Db,
    (coll, item): (&str, Key),
    q: JsonQuery<'_>,
) -> ApiResult<T> {
    let mut tx = db.begin().await?;
    keep_there(&mut tx, coll, item).await?;
    let row = q.fetch_one(&mut *tx).await;
    let row = read(row.map_err(|e| db_err(e, true))?)?;
    tx.commit().await.map_err(|e| db_err(e, true))?;
    Ok(row)
}

/// Write the revision of a change that made or changed an item. Runs in the transaction of the change.
pub(crate) async fn keep(tx: &mut Tx, audit: &Audit) -> ApiResult<()> {
    let Some(item) = audit.item.as_deref().and_then(Key::read) else {
        return Ok(());
    };
    match (audit.action.as_str(), &audit.snapshot) {
        ("create" | "update", Some(row)) => save(tx, audit, item, row).await,
        _ => Ok(()),
    }
}

/// The change of `audit` makes version `version` of the item's draft live, so that draft goes. A save of the draft at the same moment waits for
/// the change and then makes a new draft, or was first: then the draft has another version, and the change is refused with everything it wrote.
pub(crate) async fn take_draft(tx: &mut Tx, audit: &Audit, version: i64) -> ApiResult<()> {
    let taken = sqlx::query(
        "DELETE FROM headla_drafts WHERE collection = $1 AND item_key = $2 AND version = $3",
    )
    .bind(&audit.collection)
    .bind(&audit.item)
    .bind(version)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    if taken.rows_affected() == 0 {
        return Err(ApiError::conflict(DRAFT_CHANGED));
    }
    Ok(())
}

/// The change is the scheduled change `id`, which is done with it. One that another run has ended, or that somebody cancelled, in the meantime
/// is refused with everything it wrote, so no scheduled change is made twice (issue #1856).
pub(crate) async fn end_schedule(tx: &mut Tx, id: i64) -> ApiResult<()> {
    let ended = sqlx::query(
        "UPDATE headla_schedules SET state = 'done', done_at = now(), error_fields = '{}' WHERE id = $1 AND state = 'pending'",
    )
    .bind(id)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    if ended.rows_affected() == 0 {
        return Err(ApiError::conflict(SCHEDULE_OVER));
    }
    Ok(())
}

/// The end of a change that failed, unless it is over. A reason is kept only while every field it speaks of is there and no field of the collection
/// was deleted since the change was read (a change that waits keeps their names in `error_fields`, see `model::forget`, and `$5` of them were
/// there then); otherwise the general one takes its place (issue #1641). Any deleted field counts: the fields of the reason are found by the names
/// that are there afterwards, so the deleted one can be missing. Nothing ends when the collection (`$6`) or a field of the change (`$7`) got another
/// name since it was read: it was refused for a name that is not its own any more, so it waits and the next run makes it with the new one.
/// The fields of a publish are those of its draft (`$8`), as long as the draft has the version that the publish is for (issue #1931).
const FAIL: &str = "UPDATE headla_schedules s
    SET state = 'failed', done_at = now(),
        error = CASE WHEN f.gone OR cardinality(s.error_fields) > $5 THEN $4 ELSE $2 END,
        error_fields = CASE WHEN f.gone OR cardinality(s.error_fields) > $5 THEN '{}' ELSE $3 END
    FROM (SELECT id, EXISTS (
              SELECT FROM unnest($3) named WHERE NOT EXISTS (
                  SELECT FROM headla_fields h WHERE h.collection = r.collection AND h.field = named)) AS gone
          FROM headla_schedules r WHERE r.id = $1) f
    WHERE s.id = f.id AND s.state = 'pending' AND s.collection = $6 AND s.changes ?& $7
      AND NOT EXISTS (SELECT FROM headla_drafts d WHERE d.collection = s.collection AND d.item_key = s.item_key
                        AND d.version = s.draft_version AND NOT d.data ?& $8)";

/// End the change `s`, as it was read, as failed ([`RevisionRepository::fail_schedule`](super::revisions::RevisionRepository::fail_schedule)).
pub(super) async fn fail_schedule(
    db: &Db,
    s: &Schedule,
    drafted: &[String],
    failure: &Failure,
) -> ApiResult<bool> {
    let gone_before = i32::try_from(s.error_fields.len()).unwrap_or(i32::MAX);
    // The deletion of a field has the turn until it commits, so it is over or has not begun when the fields are looked at.
    let mut tx = if failure.fields.is_empty() {
        db.begin().await?.into()
    } else {
        db.begin_in_turn().await?
    };
    let names = s.changes.as_object().into_iter().flat_map(|c| c.keys());
    let names: Vec<&str> = names.map(String::as_str).collect();
    let end = sqlx::query(FAIL).bind(s.id).bind(&failure.reason);
    let end = end.bind(&failure.fields).bind(UNTOLD_REASON);
    let end = end
        .bind(gone_before)
        .bind(&s.collection)
        .bind(names)
        .bind(drafted);
    let end = end.execute(&mut **tx).await;
    let ended = end.map_err(|e| db_err(e, true))?.rows_affected() > 0;
    tx.commit().await.map(|()| ended)
}

async fn save(tx: &mut Tx, audit: &Audit, item: Key, row: &Value) -> ApiResult<()> {
    let coll = audit.collection.as_str();
    // One writer at a time numbers the versions of an item.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("{coll}:{item}"))
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    let empty = || Value::Object(Default::default());
    sqlx::query(
        "INSERT INTO headla_revisions (collection, item_key, version, action, user_id, request_id, data, before, after)
         SELECT $1, $2, COALESCE(max(version), 0) + 1, $3, $4, $5, $6, $7, $8 FROM headla_revisions WHERE collection = $1 AND item_key = $2",
    )
    .bind(coll)
    .bind(item.to_string())
    .bind(&audit.action)
    .bind(&audit.user)
    .bind(&audit.request)
    .bind(row)
    .bind(audit.before.clone().unwrap_or_else(empty))
    .bind(audit.after.clone().unwrap_or_else(empty))
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|e| db_err(e, true))
}

/// The tables that keep something of an item, by `collection` and `item_key`.
const KEPT: [&str; 3] = ["headla_revisions", "headla_drafts", "headla_schedules"];

/// The trigger function that forgets what is kept of the items that are gone, one statement for each table however many items went in one
/// statement. It runs as the owner of the tables, whoever deletes, looks for tables in `schema` only (a temporary table of the same name comes
/// last), and is planned for the number of items each time: a plan made for many items would read the whole table for one.
fn function_sql(schema: &str) -> String {
    let delete = |rows: &str| -> String {
        let of = |table| format!("DELETE FROM {table} k {rows};\n");
        KEPT.map(of).concat()
    };
    format!(
        "CREATE OR REPLACE FUNCTION headla_forget_items() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = {}, pg_temp SET plan_cache_mode = force_custom_plan AS $$
DECLARE
    coll text := TG_TABLE_NAME;
BEGIN
    IF TG_OP = 'TRUNCATE' THEN
        {}
    ELSE
        {}
    END IF;
    RETURN NULL;
END $$",
        ddl::ident(schema),
        delete("WHERE k.collection = coll"),
        delete("USING gone g WHERE k.collection = coll AND k.item_key = g.id::text"),
    )
}

/// The triggers of the table of a collection that forget what is kept of its items when they go: deleted by a request, with another item
/// (`ON DELETE CASCADE`) or by SQL, and emptied at once. The function reads the name of the table, so a rename needs nothing.
pub(crate) fn triggers_sql(table: &str) -> Vec<String> {
    let table = ddl::ident(table);
    vec![
        format!(
            "CREATE OR REPLACE TRIGGER headla_items_deleted AFTER DELETE ON {table} REFERENCING OLD TABLE AS gone \
             FOR EACH STATEMENT EXECUTE FUNCTION headla_forget_items()"
        ),
        format!(
            "CREATE OR REPLACE TRIGGER headla_items_truncated AFTER TRUNCATE ON {table} \
             FOR EACH STATEMENT EXECUTE FUNCTION headla_forget_items()"
        ),
    ]
}

/// The collections of this schema whose table has not both triggers.
const WITHOUT_TRIGGERS: &str = "SELECT c.collection FROM headla_collections c
     JOIN pg_class t ON t.relname = c.collection AND t.relnamespace = (SELECT oid FROM pg_namespace WHERE nspname = current_schema())
     WHERE (SELECT count(*) FROM pg_trigger g WHERE g.tgrelid = t.oid
              AND g.tgname IN ('headla_items_deleted', 'headla_items_truncated')) < 2
     ORDER BY c.collection";

/// At the start of a project, under its setup lock: make the function, and for each collection of an older build the triggers. What such a
/// collection still keeps of items that went without them is forgotten in the same transaction, in which nobody else writes to the table.
pub(crate) async fn watch_items(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    let schema: String = sqlx::query_scalar("SELECT current_schema()")
        .fetch_one(&mut *conn)
        .await?;
    let mut tx = conn.begin().await?;
    ddl::run(&mut tx, function_sql(&schema)).await?;
    // Whoever may run it could make it the trigger of a table of their own and name what it forgets.
    let nobody = "REVOKE ALL ON FUNCTION headla_forget_items() FROM PUBLIC";
    ddl::run(&mut tx, nobody.into()).await?;
    tx.commit().await?;
    let without: Vec<String> = sqlx::query_scalar(WITHOUT_TRIGGERS)
        .fetch_all(&mut *conn)
        .await?;
    for coll in without {
        let mut tx = conn.begin().await?;
        for statement in triggers_sql(&coll) {
            ddl::run(&mut tx, statement).await?;
        }
        for kept in KEPT {
            let left_behind = format!(
                "DELETE FROM {kept} k WHERE k.collection = $1 AND NOT EXISTS (SELECT 1 FROM {} i WHERE i.id::text = k.item_key)",
                ddl::ident(&coll)
            );
            sqlx::query(sqlx::AssertSqlSafe(left_behind))
                .bind(&coll)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
    }
    Ok(())
}
