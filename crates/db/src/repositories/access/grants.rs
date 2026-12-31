//! The statements that save and remove a grant, with its presets in the activity log (issue #1310).

use super::still_there;
use crate::repositories::model::snapshot::read_snapshot;
use crate::{commit, db_err, Db};
use headla_core::*;
use serde_json::{json, Value};
use sqlx::Postgres;

/// The presets a grant has before its change, for the log; the row is held, so they are still these when the change is written.
const GRANT_PRESETS: &str =
    "SELECT presets FROM headla_grants WHERE role_id = $1 AND collection = $2 AND privilege = $3 FOR UPDATE";
const GRANT_DELETE: &str =
    "DELETE FROM headla_grants WHERE role_id = $1 AND collection = $2 AND privilege = $3";
/// With `$7` an allow that replaces an allow keeps the presets of the row as it is at that moment, also when another request added it
/// since the read above (issue #1411). Answers the presets the grant has now.
const GRANT_SAVE: &str =
    "INSERT INTO headla_grants (role_id, collection, privilege, effect, columns, presets)
    VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (role_id, collection, privilege) DO UPDATE
    SET effect = excluded.effect, columns = excluded.columns,
        presets = CASE WHEN $7 AND headla_grants.effect = 'allow' AND excluded.effect = 'allow'
                       THEN headla_grants.presets ELSE excluded.presets END
    RETURNING id, presets";

/// The presets of a grant before and after its change, for the activity log; nothing when it had none and gets none (issue #1310).
fn note_presets(audit: &mut Audit, before: Option<Value>, after: Option<Value>) {
    if before.is_some() || after.is_some() {
        audit.before = Some(json!({ "presets": before }));
        audit.after = Some(json!({ "presets": after }));
    }
}

/// See `RoleRepository::replace_grant`.
pub(super) async fn replace(
    db: &Db,
    g: &Grant,
    effect: Option<&str>,
    presets: PresetSource,
    mut audit: Audit,
) -> ApiResult<Option<i64>> {
    let mut tx = db.begin_in_turn().await?;
    still_there::grant(&read_snapshot(&mut tx).await?, g)?;
    let fail = |e| db_err(e, true);
    let before = sqlx::query_scalar::<Postgres, Option<Value>>(GRANT_PRESETS)
        .bind(&g.role_id)
        .bind(&g.collection)
        .bind(&g.privilege)
        .fetch_optional(&mut **tx)
        .await
        .map_err(fail)?;
    let keep = presets == PresetSource::Stored;
    let given = g.presets.as_ref().filter(|_| !keep);
    let (id, after) = match effect {
        Some(effect) => sqlx::query_as::<Postgres, (i64, Option<Value>)>(GRANT_SAVE)
            .bind(&g.role_id)
            .bind(&g.collection)
            .bind(&g.privilege)
            .bind(effect)
            .bind(&g.columns)
            .bind(given.map(sqlx::types::Json))
            .bind(keep)
            .fetch_one(&mut **tx)
            .await
            .map(|(id, presets)| (Some(id), presets))
            .map_err(fail)?,
        None => sqlx::query(GRANT_DELETE)
            .bind(&g.role_id)
            .bind(&g.collection)
            .bind(&g.privilege)
            .execute(&mut **tx)
            .await
            .map(|_| (None, None))
            .map_err(fail)?,
    };
    note_presets(&mut audit, before.flatten(), after);
    commit(tx, &audit).await?;
    Ok(id)
}
