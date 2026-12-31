//! The activity repository: the log of changes, newest first unless sorted.

mod export;
mod offset;
mod security;

pub use export::{Batch, Entry, ExportBatch, ExportRepository, PgExport};
pub use security::{SecurityBatchOps, SecurityEvent};

use crate::repositories::shared::rows::{json_entries, parse};
use crate::{db_err, Db};
use async_trait::async_trait;
use headla_core::*;
use sea_query::{
    Alias, Expr, ExprTrait, Order, PostgresQueryBuilder, Query as Sq, SelectStatement,
};
use sea_query_sqlx::SqlxBinder;
use serde_json::Value;
use sqlx::{AssertSqlSafe, Postgres};

const ENTRY: &str = "jsonb_build_object('id', id, 'action', action, 'user', user_id,
        'timestamp', to_char(timestamp AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'),
        'collection', collection, 'item', item, 'ip_address', ip_address, 'user_agent', user_agent,
        'request_id', request_id, 'before', before, 'after', after)";

#[async_trait]
pub trait ActivityRepository: Send + Sync {
    /// The entries `q` asks for (sort keys are checked by the caller).
    async fn list(&self, q: &ActivityQuery) -> ApiResult<Vec<Activity>>;
    /// Remove the entries older than `days` days; how many went. The list is append-only: this
    /// goes through `headla_forget_activity`, the one function the database lets delete (retention).
    /// With `exported_to` (an exporter is on: the id every sink has sent up to), an entry above it
    /// stays, however old, until it was exported.
    async fn forget_older_than(&self, days: u32, exported_to: Option<i64>) -> ApiResult<u64>;
}

#[derive(Debug)]
pub struct PgActivityRepository {
    pub db: Db,
}

/// The table column behind a sort key.
fn column(key: &str) -> &str {
    if key == "user" {
        "user_id"
    } else {
        key
    }
}

/// WHERE: one item, collection, action, user, a range of days and one role.
fn filters(sel: &mut SelectStatement, q: &ActivityQuery) {
    if let Some((coll, item)) = &q.item {
        sel.and_where(Expr::col(Alias::new("collection")).eq(coll.as_str()));
        sel.and_where(Expr::col(Alias::new("item")).eq(item.as_str()));
    }
    for (col, value) in [
        ("collection", &q.collection),
        ("action", &q.action),
        ("user_id", &q.user),
    ] {
        if let Some(v) = value {
            sel.and_where(Expr::col(Alias::new(col)).eq(v.as_str()));
        }
    }
    // A day starts at midnight in the zone the reader sees the times in (UTC when none is named, issue #109).
    let zone = q.zone.as_deref().unwrap_or("UTC");
    if let Some(day) = &q.from {
        sel.and_where(Expr::cust_with_exprs(
            "\"timestamp\" >= CAST(CAST($1 AS date) AS timestamp) AT TIME ZONE $2",
            [Expr::val(day.as_str()), Expr::val(zone)],
        ));
    }
    if let Some(day) = &q.to {
        sel.and_where(Expr::cust_with_exprs(
            "\"timestamp\" < CAST(CAST($1 AS date) + 1 AS timestamp) AT TIME ZONE $2",
            [Expr::val(day.as_str()), Expr::val(zone)],
        ));
    }
    if let Some(role) = &q.role {
        sel.and_where(role_changes(role, q.role_scope));
    }
}

/// The entries of one role: the role itself and its grants (logged as `role:collection:privilege`). With the scope, also its
/// row policies (logged by id: a policy that still exists, or a deleted one whose entry keeps the role in `before`) and the
/// people given it or taken out of it (logged under `users`, with the roles before and after the change: the role is in one
/// list and not in the other). Every `$n` is the role's id as a bound value.
fn role_changes(role: &str, scope: RoleScope) -> Expr {
    let mut parts = vec![
        "(collection = 'roles' AND item = $1)".to_string(),
        "(collection = 'grants' AND starts_with(item, $2 || ':'))".to_string(),
    ];
    if scope.row_policies {
        parts.push(format!(
            "(collection = 'row_policies' AND (item IN (SELECT id::text FROM headla_row_policies \
             WHERE role_id = ${}) OR before->>'role_id' = ${}))",
            parts.len() * 2 - 1,
            parts.len() * 2
        ));
    }
    if scope.members {
        parts.push(format!(
            "(collection = 'users' AND COALESCE(jsonb_exists(before->'roles', ${}), false) \
             <> COALESCE(jsonb_exists(after->'roles', ${}), false))",
            parts.len() * 2 - 1,
            parts.len() * 2
        ));
    }
    // The first two parts bind the role once, every other part twice.
    let count = 2 * (parts.len() - 1);
    let sql = format!("({})", parts.join(" OR "));
    Expr::cust_with_exprs(sql, std::iter::repeat_n(role, count).map(Expr::val))
}

/// `SELECT <entry as JSON> FROM headla_activity …` for the query.
fn select(q: &ActivityQuery) -> ApiResult<SelectStatement> {
    let mut sel = Sq::select();
    sel.expr(Expr::cust(ENTRY))
        .from(Alias::new("headla_activity"));
    filters(&mut sel, q);
    for (key, desc) in parse_sort(&q.sort, &ACTIVITY_SORT)? {
        let order = if desc { Order::Desc } else { Order::Asc };
        sel.order_by(Alias::new(column(&key)), order);
    }
    // Newest first, and a stable order between equal values.
    sel.order_by(Alias::new("id"), Order::Desc);
    sel.limit(q.max_limit.rows(q.limit));
    sel.offset(std::cmp::max(q.offset, 0) as u64);
    Ok(sel)
}

#[async_trait]
impl ActivityRepository for PgActivityRepository {
    async fn forget_older_than(&self, days: u32, exported_to: Option<i64>) -> ApiResult<u64> {
        let gone: i64 = sqlx::query_scalar(
            "SELECT headla_forget_activity(now() - make_interval(days => $1), $2)",
        )
        .bind(i32::try_from(days).unwrap_or(i32::MAX))
        .bind(exported_to)
        .fetch_one(&self.db.pool)
        .await
        .map_err(|e| db_err(e, true))?;
        Ok(u64::try_from(gone).unwrap_or(0))
    }

    async fn list(&self, q: &ActivityQuery) -> ApiResult<Vec<Activity>> {
        let (sql, values) = select(q)?.build_sqlx(PostgresQueryBuilder);
        let entries = sqlx::query_scalar_with::<Postgres, Value, _>(AssertSqlSafe(sql), values);
        let found = json_entries(&self.db, entries).await?;
        let rows = q.max_limit.whole(q.limit, found)?;
        Ok(rows.into_iter().filter_map(parse).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sql(q: &ActivityQuery) -> String {
        match select(q) {
            Ok(s) => s.build(PostgresQueryBuilder).0,
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn newest_first_by_default() {
        let q = ActivityQuery {
            limit: 25,
            ..Default::default()
        };
        let text = sql(&q);
        assert!(
            text.ends_with("ORDER BY \"id\" DESC LIMIT $1 OFFSET $2"),
            "{text}"
        );
        assert!(!text.contains("WHERE"));
    }

    #[test]
    fn sort_keys_item_filter_and_one_more_than_an_answer_holds() {
        let q = ActivityQuery {
            limit: -1,
            offset: 5,
            sort: vec!["-user".into(), "action".into()],
            item: Some(("articles".into(), "1".into())),
            ..Default::default()
        };
        let text = sql(&q);
        assert!(
            text.contains("WHERE \"collection\" = $1 AND \"item\" = $2"),
            "{text}"
        );
        assert!(
            text.ends_with(
                "ORDER BY \"user_id\" DESC, \"action\" ASC, \"id\" DESC LIMIT $3 OFFSET $4"
            ),
            "{text}"
        );
    }

    #[test]
    fn filters_by_action_user_collection_and_days() {
        let q = ActivityQuery {
            limit: -1,
            action: Some("update".into()),
            user: Some("u1".into()),
            collection: Some("articles".into()),
            from: Some("2026-11-01".into()),
            to: Some("2026-11-30".into()),
            role: Some("editor".into()),
            role_scope: RoleScope {
                members: true,
                row_policies: true,
            },
            ..Default::default()
        };
        let text = sql(&q);
        for part in [
            "\"collection\" = $1",
            "\"action\" = $2",
            "\"user_id\" = $3",
            // A day starts at midnight in the zone named, bound as a value like the day (issue #109).
            "\"timestamp\" >= CAST(CAST($4 AS date) AS timestamp) AT TIME ZONE $5",
            "\"timestamp\" < CAST(CAST($6 AS date) + 1 AS timestamp) AT TIME ZONE $7",
            // Issue #423: a role's own entries, its grants (`role:collection:privilege`) and its row policies, each a bound value.
            "(collection = 'roles' AND item = $8)",
            "(collection = 'grants' AND starts_with(item, $9 || ':'))",
            "FROM headla_row_policies WHERE role_id = $10",
            "before->>'role_id' = $11",
            // A person given the role or taken out of it: the role is in the roles before or after the change, not in both.
            "COALESCE(jsonb_exists(before->'roles', $12), false)",
            "<> COALESCE(jsonb_exists(after->'roles', $13), false)",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
    }

    /// Review of issue #423: without the scope (a caller who may not read people or row policies), the role's entries are
    /// not found by the values the log hides from that caller.
    #[test]
    fn a_role_without_scope_is_its_own_entries_and_grants() {
        let q = ActivityQuery {
            role: Some("editor".into()),
            ..Default::default()
        };
        let text = sql(&q);
        assert!(text.contains("starts_with(item, $2 || ':')))"), "{text}");
        assert!(
            !text.contains("row_policies") && !text.contains("jsonb_exists"),
            "{text}"
        );
        let members = ActivityQuery {
            role_scope: RoleScope {
                members: true,
                row_policies: false,
            },
            ..q
        };
        let text = sql(&members);
        assert!(text.contains("jsonb_exists(before->'roles', $3)"), "{text}");
        assert!(!text.contains("headla_row_policies"), "{text}");
    }

    #[test]
    fn unknown_sort_keys_are_refused() {
        let q = ActivityQuery {
            sort: vec!["ip_address; DROP TABLE x".into()],
            ..Default::default()
        };
        assert!(sql(&q).contains("Can't sort by"));
    }
}
