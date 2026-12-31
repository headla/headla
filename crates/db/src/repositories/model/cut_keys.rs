//! Keys from before issue #1857, which could have 64 characters: PostgreSQL keeps [`MAX_KEY_LEN`] of a name, so the table or the column of
//! such a key has a shorter name than the data model says (issue #1925). Only a person can choose another key, so a start names them.

use crate::Db;
use headla_core::model::MAX_KEY_LEN;

/// The keys of collections, and of fields as `collection.field`, that have more than `$1` characters.
const CUT: &str = "SELECT collection FROM headla_collections WHERE length(collection) > $1
     UNION ALL SELECT collection || '.' || field FROM headla_fields WHERE length(field) > $1 ORDER BY 1";

/// At a start: log the keys that PostgreSQL cut and what to do about them. They mostly work, so they never stop the start.
pub(crate) async fn tell(db: &Db) {
    let cut = sqlx::query_scalar::<_, String>(CUT).bind(MAX_KEY_LEN as i32);
    match cut.fetch_all(&db.pool).await {
        Ok(keys) if keys.is_empty() => {}
        Ok(keys) => tracing::warn!(
            ?keys,
            "these keys have more than {MAX_KEY_LEN} characters, and PostgreSQL keeps no more of a name: rename them in the data model; an import refuses a model that has them"
        ),
        Err(e) => tracing::warn!(error = %e, "could not look for keys that PostgreSQL cut"),
    }
}
