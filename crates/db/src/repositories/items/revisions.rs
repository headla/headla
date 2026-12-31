//! Revisions, drafts and scheduled changes of items (issue #26) in PostgreSQL, read and written for the services, which check the caller's grants on
//! the collection first. The tables are system tables. A revision is written in the transaction of the change it records (`revision_write`).

use super::revision_write::{fail_schedule, written};
use crate::repositories::shared::rows::{changed_any, json_entries, json_query};
use crate::{db_err, Db};
use async_trait::async_trait;
use headla_core::items::revisions::{Draft, Failure, Kept, Revision, Schedule};
use headla_core::*;
use serde_json::Value;
use sqlx::Postgres;

/// A timestamp as UTC text, `2026-11-29T10:00:00Z`.
macro_rules! utc {
    ($col:literal) => {
        concat!(
            "to_char(",
            $col,
            " AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')"
        )
    };
}

const REVISION: &str = concat!(
    "SELECT jsonb_build_object('id', id, 'collection', collection, 'item', COALESCE(to_jsonb(item), to_jsonb(item_key)), 'version', version, 'action', action, 'user', user_id, 'created_at', ",
    utc!("created_at"),
    ", 'request_id', request_id, 'data', data, 'before', before, 'after', after) FROM headla_revisions"
);

/// The columns of a draft, as the object `Draft` reads.
const DRAFT_FIELDS: &str = concat!(
    "jsonb_build_object('collection', collection, 'item', COALESCE(to_jsonb(item), to_jsonb(item_key)), 'version', version, 'data', data, 'presets', presets, 'previous_version', previous_version, 'user', user_id, 'updated_at', ",
    utc!("updated_at"),
    ")"
);

/// The columns of a schedule, as the object `Schedule` reads.
const SCHEDULE_FIELDS: &str = concat!(
    "jsonb_build_object('id', id, 'collection', collection, 'item', COALESCE(to_jsonb(item), to_jsonb(item_key)), 'run_at', ",
    utc!("run_at"),
    ", 'action', action, 'changes', changes, 'presets', presets, 'draft_version', draft_version, 'user', user_id, 'created_at', ",
    utc!("created_at"),
    ", 'state', state, 'error', error, 'error_fields', error_fields, 'tries', tries)"
);

/// A change to set for a time: when (seconds since 1970), the action, its fields, and the version of the draft that a publish is for.
pub type Plan<'a> = (i64, &'a str, &'a Kept, Option<i64>);

#[async_trait]
pub trait RevisionRepository: Send + Sync {
    /// The revisions of an item, newest first; more memory of them than an answer holds is refused while they are read.
    async fn list(
        &self,
        coll: &str,
        item: Key,
        limit: i64,
        offset: i64,
    ) -> ApiResult<Vec<Revision>>;
    /// One version of an item.
    async fn get(&self, coll: &str, item: Key, version: i32) -> ApiResult<Option<Revision>>;
    /// Keep the newest `keep` revisions of each item and forget the rest; how many went.
    async fn prune(&self, keep: u32) -> ApiResult<u64>;
    /// The draft of an item.
    async fn draft(&self, coll: &str, item: Key) -> ApiResult<Option<Draft>>;
    /// Add `kept` to the draft of an item; the draft as it is now. A field sent now takes the new value, one sent before stays, and a
    /// preset gives only what was never sent: those of this save take the place of those of an earlier one. Its version goes up. `404` when the
    /// item is gone.
    async fn put_draft(
        &self,
        coll: &str,
        item: Key,
        kept: &Kept,
        user: Option<&str>,
    ) -> ApiResult<Draft>;
    /// Throw the draft away; whether there was one.
    async fn drop_draft(&self, coll: &str, item: Key) -> ApiResult<bool>;
    /// Set a change for a time; `404` when the item is gone.
    async fn add_schedule(
        &self,
        coll: &str,
        item: Key,
        plan: Plan<'_>,
        user: Option<&str>,
    ) -> ApiResult<Schedule>;
    /// The schedules of an item: those still to happen first, then the newest that are over.
    async fn schedules(&self, coll: &str, item: Key) -> ApiResult<Vec<Schedule>>;
    /// Cancel a schedule that has not run; whether it was one.
    async fn cancel_schedule(&self, coll: &str, item: Key, id: i64) -> ApiResult<bool>;
    /// The first change that is due and is none of `tried`, with one more try counted: those that were tried less often come first, and a change
    /// comes after the earlier ones of its item. It still waits: the change of the item ends it (`Attachments::schedule`), so one that is given
    /// up in the middle is not lost, and of two that make it at the same time only one is written.
    async fn next_due(&self, tried: &[i64]) -> ApiResult<Option<Schedule>>;
    /// The change `s`, as it was read, has failed for the reason `failure`, of which a general one is kept when a field it speaks of is gone, or any
    /// field of the collection was deleted since `s` was read. False when it was over already, and stays as it ended, and when its collection or
    /// one of its fields was renamed since: then it waits, with the new name. The fields of a publish are those of its draft, `drafted` as they were
    /// named before it was made.
    async fn fail_schedule(
        &self,
        s: &Schedule,
        drafted: &[String],
        failure: &Failure,
    ) -> ApiResult<bool>;
}

#[derive(Debug)]
pub struct PgRevisionRepository {
    pub db: Db,
}

pub(super) fn read<T: serde::de::DeserializeOwned>(v: Value) -> ApiResult<T> {
    serde_json::from_value(v)
        .map_err(|e| ApiError::internal(format!("a stored version could not be read: {e}")))
}

impl PgRevisionRepository {
    async fn rows<T: serde::de::DeserializeOwned>(
        &self,
        sql: String,
        binds: (&str, String, i64, i64),
    ) -> ApiResult<Vec<T>> {
        let (coll, a, b, c) = binds;
        let found = sqlx::query_scalar::<Postgres, Value>(sqlx::AssertSqlSafe(sql))
            .bind(coll)
            .bind(a)
            .bind(b)
            .bind(c)
            .fetch_all(&self.db.pool)
            .await;
        let found = found.map_err(|e| db_err(e, false))?;
        found.into_iter().map(read).collect()
    }
}

#[async_trait]
impl RevisionRepository for PgRevisionRepository {
    async fn list(
        &self,
        coll: &str,
        item: Key,
        limit: i64,
        offset: i64,
    ) -> ApiResult<Vec<Revision>> {
        let sql = format!("{REVISION} WHERE collection = $1 AND item_key = $2 ORDER BY version DESC LIMIT $3 OFFSET $4");
        let q = json_query(sql).bind(coll).bind(item.to_string());
        let found = json_entries(&self.db, q.bind(limit).bind(offset)).await?;
        found.into_iter().map(read).collect()
    }

    async fn get(&self, coll: &str, item: Key, version: i32) -> ApiResult<Option<Revision>> {
        let sql = format!(
            "{REVISION} WHERE collection = $1 AND item_key = $2 AND version = $3 AND $4 = 0"
        );
        Ok(self
            .rows::<Revision>(sql, (coll, item.to_string(), i64::from(version), 0))
            .await?
            .into_iter()
            .next())
    }

    async fn prune(&self, keep: u32) -> ApiResult<u64> {
        sqlx::query(
            "DELETE FROM headla_revisions r USING
               (SELECT id, row_number() OVER (PARTITION BY collection, item_key ORDER BY version DESC) AS place FROM headla_revisions) n
             WHERE r.id = n.id AND n.place > $1",
        )
        .bind(i64::from(keep))
        .execute(&self.db.pool)
        .await
        .map(|r| r.rows_affected())
        .map_err(|e| db_err(e, true))
    }

    async fn draft(&self, coll: &str, item: Key) -> ApiResult<Option<Draft>> {
        let sql = format!(
            "SELECT {DRAFT_FIELDS} FROM headla_drafts WHERE collection = $1 AND item_key = $2 AND $3 = 0 AND $4 = 0"
        );
        Ok(self
            .rows::<Draft>(sql, (coll, item.to_string(), 0, 0))
            .await?
            .into_iter()
            .next())
    }

    async fn put_draft(
        &self,
        coll: &str,
        item: Key,
        kept: &Kept,
        user: Option<&str>,
    ) -> ApiResult<Draft> {
        // One statement, so the answer is what this save wrote, also when somebody throws the draft away at the same time.
        let sql = format!(
            "INSERT INTO headla_drafts AS d (collection, item_key, data, presets, user_id) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (collection, item_key) DO UPDATE
             SET data = EXCLUDED.data || (d.data - d.presets) || (EXCLUDED.data - EXCLUDED.presets),
                 presets = ARRAY(SELECT p FROM unnest(EXCLUDED.presets) p WHERE NOT (d.data - d.presets) ? p),
                 user_id = EXCLUDED.user_id, updated_at = now(), previous_version = d.version, version = DEFAULT
             RETURNING {DRAFT_FIELDS}"
        );
        let q = json_query(sql).bind(coll).bind(item.to_string());
        let q = q.bind(&kept.fields).bind(&kept.presets).bind(user);
        written(&self.db, (coll, item), q).await
    }

    async fn drop_draft(&self, coll: &str, item: Key) -> ApiResult<bool> {
        let q = sqlx::query("DELETE FROM headla_drafts WHERE collection = $1 AND item_key = $2")
            .bind(coll)
            .bind(item.to_string());
        changed_any(&self.db, q).await
    }

    async fn add_schedule(
        &self,
        coll: &str,
        item: Key,
        plan: Plan<'_>,
        user: Option<&str>,
    ) -> ApiResult<Schedule> {
        let (run_at, action, kept, draft) = plan;
        let sql = format!(
            "INSERT INTO headla_schedules (collection, item_key, run_at, action, changes, presets, user_id, draft_version)
             VALUES ($1, $2, to_timestamp($3), $4, $5, $6, $7, $8)
             RETURNING {SCHEDULE_FIELDS}"
        );
        let q = json_query(sql).bind(coll).bind(item.to_string());
        let q = q.bind(run_at as f64).bind(action).bind(&kept.fields);
        let q = q.bind(&kept.presets).bind(user).bind(draft);
        written(&self.db, (coll, item), q).await
    }

    async fn schedules(&self, coll: &str, item: Key) -> ApiResult<Vec<Schedule>> {
        let sql = format!(
            "SELECT {SCHEDULE_FIELDS} FROM headla_schedules WHERE collection = $1 AND item_key = $2 AND $3 = 0 AND $4 = 0
             ORDER BY (state = 'pending') DESC, run_at ASC, id ASC LIMIT 50"
        );
        self.rows(sql, (coll, item.to_string(), 0, 0)).await
    }

    async fn cancel_schedule(&self, coll: &str, item: Key, id: i64) -> ApiResult<bool> {
        let q = sqlx::query(
            "UPDATE headla_schedules SET state = 'cancelled', done_at = now(), error_fields = '{}'
             WHERE id = $1 AND collection = $2 AND item_key = $3 AND state = 'pending'",
        )
        .bind(id)
        .bind(coll)
        .bind(item.to_string());
        changed_any(&self.db, q).await
    }

    async fn next_due(&self, tried: &[i64]) -> ApiResult<Option<Schedule>> {
        // One that ends in this moment is locked, and left to the run that ends it.
        let sql = format!(
            "UPDATE headla_schedules SET tries = tries + 1 WHERE id = (
                 SELECT s.id FROM headla_schedules s
                 WHERE s.state = 'pending' AND s.run_at <= now() AND s.id <> ALL ($1) AND NOT EXISTS (
                     SELECT FROM headla_schedules e WHERE e.collection = s.collection AND e.item_key = s.item_key
                         AND e.state = 'pending' AND (e.run_at, e.id) < (s.run_at, s.id))
                 ORDER BY s.tries, s.run_at, s.id LIMIT 1 FOR UPDATE SKIP LOCKED)
             RETURNING {SCHEDULE_FIELDS}"
        );
        let due = json_query(sql).bind(tried);
        let due = due.fetch_optional(&self.db.pool).await;
        due.map_err(|e| db_err(e, true))?.map(read).transpose()
    }

    async fn fail_schedule(
        &self,
        s: &Schedule,
        drafted: &[String],
        failure: &Failure,
    ) -> ApiResult<bool> {
        fail_schedule(&self.db, s, drafted, failure).await
    }
}
