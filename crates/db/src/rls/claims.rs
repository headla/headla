//! The claims of a request in its transaction: who the caller is, the fields of the signed-in person that rules may
//! name, and the time zone of the project.

use crate::db_err;
use headla_core::ApiResult;
use serde_json::Value;
use sqlx::PgConnection;

/// Sets `request.jwt.claims` to `$1` with `me` and `tz`. `me` holds the fields of `auth_person::FIELDS`, read from the people table by
/// the `sub` claim (`auth.me()` reads it, issue #1138). They are read with every request, so a change counts from the next one. A `me`
/// in `$1` is dropped first, and without a person of that id there is none, so `me` never comes from anywhere else. `tz` is the
/// project's time zone (`auth.time_zone()` reads it, issue #1137). It is added after the claims and also when the project has none,
/// so a `tz` in `$1` never counts.
const SET_CLAIMS: &str = "SELECT set_config('request.jwt.claims', (given.claims - 'me' || coalesce(
        (SELECT jsonb_build_object('me', jsonb_build_object(
             'email', person.email, 'first_name', person.first_name, 'last_name', person.last_name))
         FROM headla_users person WHERE person.id = given.claims ->> 'sub'),
        '{}'::jsonb) || jsonb_build_object('tz',
        (SELECT default_time_zone FROM headla_settings WHERE id = 1)))::text, true)
    FROM (SELECT $1::jsonb AS claims) given";

/// Set the claims until the end of the transaction. Run it before the database role is switched: the request roles may not read
/// the people table or the settings.
pub(crate) async fn set(conn: &mut PgConnection, claims: &Value) -> ApiResult<()> {
    sqlx::query(SET_CLAIMS)
        .bind(claims.to_string())
        .execute(conn)
        .await
        .map(|_| ())
        .map_err(|e| db_err(e, false))
}

/// It lives under `tests/` because it reads `DATABASE_URL` from the environment.
#[cfg(test)]
#[path = "tests/claims.rs"]
mod db_tests;
