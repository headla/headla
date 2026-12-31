//! The preferences of a person, one row each in `headla_user_preferences`: the theme choice and the custom theme, the language
//! and the time zone they chose, the size of the text and the font.

use crate::{commit, db_err, Db, Tx};
use headla_core::users::personal::{Personal, PersonalChange};
use headla_core::users::reading::Reading;
use headla_core::users::theme::{CustomTheme, Preferences, ThemeChange};
use headla_core::{ApiResult, Audit};
use serde_json::Value;
use sqlx::Postgres;

/// The preferences of `id`; a person who never chose follows the system. A stored custom theme that no longer passes the checks
/// is left out (`Preferences::stored`).
pub(super) async fn get(db: &Db, id: &str) -> ApiResult<Preferences> {
    let row: Option<(String, Option<Value>)> = sqlx::query_as::<Postgres, _>(
        "SELECT theme, custom_theme FROM headla_user_preferences WHERE user_id = $1",
    )
    .bind(id)
    .fetch_optional(&db.pool)
    .await
    .map_err(|e| db_err(e, false))?;
    let Some((theme, custom)) = row else {
        return Ok(Preferences::default());
    };
    Ok(Preferences::stored(&theme, &custom.unwrap_or(Value::Null)))
}

/// The language and the time zone `id` chose (each none until chosen).
pub(super) async fn personal(db: &Db, id: &str) -> ApiResult<Personal> {
    let row: Option<(Option<String>, Option<String>)> = sqlx::query_as::<Postgres, _>(
        "SELECT language, time_zone FROM headla_user_preferences WHERE user_id = $1",
    )
    .bind(id)
    .fetch_optional(&db.pool)
    .await
    .map_err(|e| db_err(e, false))?;
    let (language, time_zone) = row.unwrap_or_default();
    Ok(Personal {
        language,
        time_zone,
    })
}

/// The size of the text and the font `id` chose (a person who never chose reads the default of both).
pub(super) async fn reading(db: &Db, id: &str) -> ApiResult<Reading> {
    let row: Option<(String, String)> = sqlx::query_as::<Postgres, _>(
        "SELECT text_size, font FROM headla_user_preferences WHERE user_id = $1",
    )
    .bind(id)
    .fetch_optional(&db.pool)
    .await
    .map_err(|e| db_err(e, false))?;
    Ok(
        row.map_or_else(Reading::default, |(text_size, font)| Reading {
            text_size,
            font,
        }),
    )
}

/// Make the row of `id` when there is none, so a change can lock it while it reads and writes it.
async fn make_row(tx: &mut Tx, id: &str) -> ApiResult<()> {
    sqlx::query::<Postgres>(
        "INSERT INTO headla_user_preferences (user_id) VALUES ($1) ON CONFLICT (user_id) DO NOTHING",
    )
    .bind(id)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    Ok(())
}

/// Save the reading choice of `id` and log the change. Only the column a word is given for is written (the other keeps what is stored,
/// even when another request changed it a moment ago), so two quick requests, one for the size and one for the font, both stay. The row
/// is made when there is none and locked while it is read and written, so whether the choice changed is decided on what is stored, not
/// on an older read: only a change is written and logged. The theme and the language stay. The answer is what is stored.
pub(super) async fn set_reading(
    db: &Db,
    id: &str,
    text_size: Option<&str>,
    font: Option<&str>,
    audit: Audit,
) -> ApiResult<Reading> {
    let mut tx = db.begin().await?;
    make_row(&mut tx, id).await?;
    let (old_size, old_font): (String, String) = sqlx::query_as::<Postgres, _>(
        "SELECT text_size, font FROM headla_user_preferences WHERE user_id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| db_err(e, true))?;
    let now = Reading {
        text_size: text_size.map_or(old_size.clone(), String::from),
        font: font.map_or(old_font.clone(), String::from),
    };
    if (&now.text_size, &now.font) == (&old_size, &old_font) {
        return Ok(now);
    }
    sqlx::query::<Postgres>(
        "UPDATE headla_user_preferences SET text_size = $2, font = $3 WHERE user_id = $1",
    )
    .bind(id)
    .bind(&now.text_size)
    .bind(&now.font)
    .execute(&mut *tx)
    .await
    .map_err(|e| db_err(e, true))?;
    commit(tx, &audit).await?;
    Ok(now)
}

/// Save what the change `c` names of `id`'s language and time zone (the row is made when there is none; the theme and what the change
/// leaves out stay, even when another change wrote it a moment ago) and log it; the answer is both choices as stored.
pub(super) async fn set_personal(
    db: &Db,
    id: &str,
    c: &PersonalChange,
    audit: Audit,
) -> ApiResult<Personal> {
    let mut tx = db.begin().await?;
    let (language, time_zone): (Option<String>, Option<String>) = sqlx::query_as::<Postgres, _>(
        "INSERT INTO headla_user_preferences (user_id, language, time_zone) VALUES ($1, $2, $3)
         ON CONFLICT (user_id) DO UPDATE SET
           language = CASE WHEN $4 THEN EXCLUDED.language ELSE headla_user_preferences.language END,
           time_zone = CASE WHEN $5 THEN EXCLUDED.time_zone ELSE headla_user_preferences.time_zone END
         RETURNING language, time_zone",
    )
    .bind(id)
    .bind(c.language.clone().flatten())
    .bind(c.time_zone.clone().flatten())
    .bind(c.language.is_some())
    .bind(c.time_zone.is_some())
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| db_err(e, true))?;
    commit(tx, &audit).await?;
    Ok(Personal {
        language,
        time_zone,
    })
}

/// Save what the change `c` names of `id`'s theme preferences and log it. What it leaves out keeps what is stored, so a choice
/// and a custom theme saved at the same moment both stay: the row is locked while it is read and written. Whether the choice "custom" still
/// has its colours is decided on what is stored, and a change that leaves it without them is refused. A stored "custom" whose colours no
/// longer pass the checks reads as "system" and is stored as that here, so a later change of the colours alone never brings it back.
pub(super) async fn set(db: &Db, id: &str, c: &ThemeChange, audit: Audit) -> ApiResult<()> {
    let mut tx = db.begin().await?;
    make_row(&mut tx, id).await?;
    let (theme, custom): (String, Option<Value>) = sqlx::query_as::<Postgres, _>(
        "SELECT theme, custom_theme FROM headla_user_preferences WHERE user_id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| db_err(e, true))?;
    let now = c.apply(&Preferences::stored(&theme, &custom.unwrap_or(Value::Null)))?;
    sqlx::query::<Postgres>(
        "UPDATE headla_user_preferences SET theme = $2,
           custom_theme = CASE WHEN $3 THEN $4 ELSE custom_theme END
         WHERE user_id = $1",
    )
    .bind(id)
    .bind(now.choice.id())
    .bind(c.custom.is_some())
    .bind(c.custom.iter().flatten().next().map(CustomTheme::export))
    .execute(&mut *tx)
    .await
    .map_err(|e| db_err(e, true))?;
    commit(tx, &audit).await
}
