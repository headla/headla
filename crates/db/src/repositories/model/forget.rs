//! What a deleted field or collection takes with it from the rows that name it, in the transaction that deletes it: something made later under
//! the same name would otherwise have the old access from its first moment, although nobody gave it (issue #1458), and whoever may read it
//! would be told what the reason of a failed scheduled change said of the old field (issue #1641).

use crate::repositories::shared::rows::RunIn;
use crate::Tx;
use headla_core::items::revisions::UNTOLD_REASON;
use headla_core::ApiResult;

/// The field leaves the column lists and the presets of the grants on its collection. A list that becomes empty stays an empty list,
/// because a grant without one gives every field. A preset would fill a new field with a value nobody checked for it (issue #1411).
const GRANTS: &str = "UPDATE headla_grants
    SET columns = array_remove(columns, $2::text), presets = NULLIF(presets - $2::text, '{}'::jsonb)
    WHERE collection = $1 AND ($2::text = ANY(columns) OR presets ? $2::text)";
/// A reason that speaks of the field goes whole, with the other fields it speaks of: it is one text. A change that waits has no reason yet:
/// it keeps the name of the field until it ends, so the reason of one that is made just now cannot speak of the field, also when a new one has the name.
const REASONS: &str = "UPDATE headla_schedules
    SET error = CASE WHEN state = 'pending' THEN error ELSE $3 END,
        error_fields = CASE WHEN state = 'pending' THEN array_append(error_fields, $2) ELSE '{}' END
    WHERE collection = $1 AND (state = 'pending' OR $2 = ANY(error_fields))";
const COLLECTION: &str = "DELETE FROM headla_grants WHERE collection = $1";

pub(crate) async fn field(tx: &mut Tx, coll: &str, field: &str) -> ApiResult<()> {
    let grants = sqlx::query(GRANTS).bind(coll).bind(field);
    grants.run_in(tx).await?;
    let reasons = sqlx::query(REASONS).bind(coll).bind(field);
    reasons.bind(UNTOLD_REASON).run_in(tx).await
}

/// The schedules of the items of a collection go with its row (`ON DELETE CASCADE`).
pub(crate) async fn collection(tx: &mut Tx, coll: &str) -> ApiResult<()> {
    sqlx::query(COLLECTION).bind(coll).run_in(tx).await
}
