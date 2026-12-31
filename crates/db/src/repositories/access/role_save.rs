//! How a role is saved: the statements for a whole role and for a change, what the database refuses about the base of a role, and the
//! base and the address list before and after in the log entry.

use crate::repositories::shared::rows::change_and_commit;
use crate::{db_err, Db};
use headla_core::*;
use serde_json::{json, Map, Value};
use sqlx::postgres::PgArguments;
use sqlx::query::Query;
use sqlx::Postgres;

// Neither statement writes the superuser flag: only the built-in role setup does (`auth/setup.rs`, issue #508).
pub(super) const UPSERT: &str = "INSERT INTO headla_roles (id, key, name, description, require_two_factor, admin_access, ip_allow, based_on)
    VALUES ($1, $2, $3, $4, $5, $6, COALESCE($7, '{}'), $8)
    ON CONFLICT (id) DO UPDATE SET key = excluded.key, name = excluded.name, description = excluded.description,
    require_two_factor = excluded.require_two_factor, admin_access = excluded.admin_access,
    ip_allow = COALESCE($7, headla_roles.ip_allow), based_on = excluded.based_on";
/// Every name in a `COALESCE` is the stored value, read under the lock of the row (issue #1180). `$8` says
/// whether the change is about the base, because the base `$9` can be NULL to clear it (issue #1198).
pub(super) const UPDATE: &str =
    "UPDATE headla_roles SET key = NULLIF(COALESCE($2, key), ''), name = COALESCE($3, name),
    description = COALESCE($4, description), require_two_factor = COALESCE($5, require_two_factor),
    admin_access = COALESCE($6, admin_access), ip_allow = COALESCE($7, ip_allow),
    based_on = CASE WHEN $8 THEN $9 ELSE based_on END
    WHERE id = $1 AND kind = 'role'";
/// The saved address list and base of a role, held until the transaction ends, so two changes at once each log what they replaced. The
/// lock is the one the save itself takes: the key stays free, or two roles that get each other as a base at once would wait for each
/// other for ever (issue #1387).
const HOLD: &str = "SELECT ip_allow, based_on FROM headla_roles WHERE id = $1 FOR NO KEY UPDATE";

/// What a save writes of the values its log entry holds; None for one it does not name.
pub(super) struct Logged<'a> {
    pub list: Option<&'a [String]>,
    pub base: Option<Option<&'a str>>,
}

/// What the database refused about a base (the foreign key of `based_on`), said as `refusal`; any other error as it is. The roles
/// are checked before the statement, so this is only for two changes at the same moment.
pub(super) fn base_err(e: sqlx::Error, refusal: ApiError) -> ApiError {
    let constraint = e.as_database_error().and_then(|d| d.constraint());
    if constraint == Some("headla_roles_based_on_fkey") {
        refusal
    } else {
        db_err(e, true)
    }
}

/// Run `q`, which saves the role `id`, and commit it with `audit`; false when it changed no role (nothing is written). The entry also
/// holds the values of `new` before and after, beside what it holds already.
pub(super) async fn save(
    db: &Db,
    q: Query<'_, Postgres, PgArguments>,
    id: &str,
    new: Logged<'_>,
    mut audit: Audit,
) -> ApiResult<bool> {
    let mut tx = db.begin().await?;
    if new.list.is_some() || new.base.is_some() {
        let before = sqlx::query_as::<Postgres, (Vec<String>, Option<String>)>(HOLD)
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| db_err(e, false))?;
        log(&mut audit, before, &new);
    }
    let gone = |e| {
        base_err(
            e,
            ApiError::field("based_on", "That role doesn't exist any more."),
        )
    };
    change_and_commit(tx, q, &audit, gone).await
}

/// Put the list and the base `before` the save (None: the role is new) and the ones in `new` into the entry: a list that the save names,
/// and a base that it changes.
fn log(audit: &mut Audit, before: Option<(Vec<String>, Option<String>)>, new: &Logged<'_>) {
    let (is_there, (list, base)) = (before.is_some(), before.unwrap_or_default());
    let mut keep = |name: &str, old: Value, new: Value| {
        if is_there {
            set(&mut audit.before, name, old);
        }
        set(&mut audit.after, name, new);
    };
    if let Some(new) = new.list {
        keep("ip_allow", json!(list), json!(new));
    }
    if let Some(new) = new.base.filter(|new| *new != base.as_deref()) {
        keep("based_on", json!(base), json!(new));
    }
}

/// Set `name` to `value` in the values of a log entry.
fn set(values: &mut Option<Value>, name: &str, value: Value) {
    let values = values.get_or_insert_with(|| Value::Object(Map::new()));
    if let Value::Object(kept) = values {
        kept.insert(name.into(), value);
    }
}
