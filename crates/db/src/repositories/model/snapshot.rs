//! The snapshot repository: load the schema snapshot (collections with fields, roles, access
//! policies and their roles, grants, row policies, memberships) as JSON rows.

use crate::{db_err, Db};
use async_trait::async_trait;
use headla_core::*;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sqlx::{PgConnection, Postgres};

const COLLECTIONS: &str =
    "SELECT to_jsonb(c) FROM headla_collections c ORDER BY c.sort, c.collection";
const FIELDS: &str = "SELECT to_jsonb(x) FROM (
    SELECT f.collection AS owner, f.field, f.label, f.type, f.required, f.readonly, f.hidden, f.searchable, f.full_text,
           f.is_unique AS \"unique\",
           EXISTS (SELECT 1 FROM headla_indexes i WHERE i.collection = f.collection AND i.fields = ARRAY[f.field]) AS \"index\",
           f.default_value, f.choices, f.kind, f.help_text,
           f.control, f.control_options, f.format, f.format_options, f.place, f.width, f.section, f.collapsible,
           f.formula, f.rules,
           r.to_collection AS related_collection, r.on_delete, r.related_field, r.junction_collection, r.junction_field
    FROM headla_fields f
    LEFT JOIN headla_relations r ON r.from_collection = f.collection AND r.from_field = f.field
    ORDER BY f.collection, f.sort, f.field) x";
const INDEXES: &str = "SELECT to_jsonb(x) FROM (
    SELECT collection, name, fields, is_unique AS \"unique\" FROM headla_indexes WHERE cardinality(fields) > 1 ORDER BY collection, name) x";
const ROLES: &str = "SELECT to_jsonb(r) FROM headla_roles r WHERE r.kind = 'role'
    ORDER BY r.is_superuser DESC, r.name";
/// The access policies are rows of the roles table that no role look-up may see (issue #1118).
const POLICIES: &str =
    "SELECT to_jsonb(r) FROM headla_roles r WHERE r.kind = 'policy' ORDER BY r.name";
const GRANTS: &str = "SELECT to_jsonb(g) FROM headla_grants g ORDER BY g.id";
const ROW_POLICIES: &str = "SELECT to_jsonb(p) FROM headla_row_policies p ORDER BY p.id";
const ALIASES: &str = "SELECT to_jsonb(x) FROM (
    SELECT kind, collection, old_key, new_key, extract(epoch FROM expires_at)::bigint AS expires,
           extract(epoch FROM created_at)::bigint AS created
    FROM headla_aliases WHERE expires_at > now() ORDER BY id) x";
/// Only memberships of a role: a policy has no members, whatever the table says.
const MEMBERSHIPS: &str = "SELECT to_jsonb(ur) FROM headla_user_roles ur
    JOIN headla_roles r ON r.id = ur.role_id AND r.kind = 'role'
    JOIN headla_users u ON u.id = ur.user_id WHERE u.status = 'active'
    ORDER BY ur.user_id, ur.role_id";
/// Only a policy attached to a role: a link whose sides are of any other kinds is dropped, whatever the table says (issue #1327).
const ROLE_POLICIES: &str = "SELECT to_jsonb(rp) FROM headla_role_policies rp
    JOIN headla_roles r ON r.id = rp.role_id AND r.kind = 'role'
    JOIN headla_roles p ON p.id = rp.policy_id AND p.kind = 'policy'
    ORDER BY rp.role_id, rp.policy_id";

#[async_trait]
pub trait SnapshotRepository: Send + Sync {
    async fn load(&self) -> ApiResult<Snapshot>;
}

#[derive(Debug)]
pub struct PgSnapshotRepository {
    pub db: Db,
}

#[async_trait]
impl SnapshotRepository for PgSnapshotRepository {
    async fn load(&self) -> ApiResult<Snapshot> {
        self.db.load_snapshot().await
    }
}

async fn json_rows(conn: &mut PgConnection, sql: &'static str) -> ApiResult<Vec<Value>> {
    sqlx::query_scalar::<Postgres, Value>(sql)
        .fetch_all(conn)
        .await
        .map_err(|e| db_err(e, false))
}

/// Rows decoded as `T`; rows that don't decode are skipped.
async fn rows_as<T: DeserializeOwned>(
    conn: &mut PgConnection,
    sql: &'static str,
) -> ApiResult<Vec<T>> {
    Ok(json_rows(conn, sql)
        .await?
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect())
}

async fn collections_with_fields(conn: &mut PgConnection) -> ApiResult<Vec<Collection>> {
    let mut collections: Vec<Collection> = rows_as(conn, COLLECTIONS).await?;
    for v in json_rows(conn, FIELDS).await? {
        let owner = v["owner"].as_str().unwrap_or("").to_string();
        let f = serde_json::from_value::<Field>(v)
            .map_err(|e| ApiError::internal(format!("bad field row: {e}")))?;
        if let Some(c) = collections.iter_mut().find(|c| c.collection == owner) {
            c.fields.push(f);
        }
    }
    for v in json_rows(conn, INDEXES).await? {
        let owner = v["collection"].as_str().unwrap_or("").to_string();
        if let (Some(c), Ok(index)) = (
            collections.iter_mut().find(|c| c.collection == owner),
            serde_json::from_value::<Index>(v),
        ) {
            c.indexes.push(index);
        }
    }
    Ok(collections)
}

/// The whole snapshot, read on `conn`. Its queries see one moment only in a transaction that sees one (`REPEATABLE READ`).
pub(crate) async fn read_snapshot(conn: &mut PgConnection) -> ApiResult<Snapshot> {
    let mut snap = Snapshot {
        collections: collections_with_fields(conn).await?,
        roles: rows_as(conn, ROLES).await?,
        policies: rows_as(conn, POLICIES).await?,
        grants: rows_as(conn, GRANTS).await?,
        row_policies: rows_as(conn, ROW_POLICIES).await?,
        user_roles: rows_as(conn, MEMBERSHIPS).await?,
        role_policies: rows_as(conn, ROLE_POLICIES).await?,
        aliases: rows_as(conn, ALIASES).await?,
    };
    // A relation holds the keys of the collection it points at, so each one learns that collection's key kind (issue #286).
    snap.link_keys();
    Ok(snap)
}

impl Db {
    /// The whole snapshot as it is at one moment (issue #1408): a change saved while it is read is in all of its lists or in none, so
    /// no grant comes without its role or policy.
    pub async fn load_snapshot(&self) -> ApiResult<Snapshot> {
        let mut tx = self.read_of_one_moment().await?;
        let snap = read_snapshot(&mut tx).await?;
        tx.commit().await.map_err(|e| db_err(e, false))?;
        Ok(snap)
    }
}

#[cfg(test)]
mod tests {
    /// Issue #817: a query never compares an id with a value that can no longer be an id. The order of
    /// `GET /roles` without sort is checked by `roles_keep_the_stored_order_unless_a_sort_is_asked_for`
    /// (`crates/server/tests/role_list_order.rs`); that order is the same with or without the dead
    /// comparison, so only the query text shows the old ids. Issue #861: the test looks for the old ids
    /// only, not for `CASE`, so a later `CASE` on another column does not fail it.
    #[test]
    fn the_roles_query_names_no_old_role_id() {
        for old in ["'anon'", "'authenticated'"] {
            assert!(
                !super::ROLES.contains(old),
                "the roles query still has {old}: roles have UUID ids"
            );
        }
    }
}
