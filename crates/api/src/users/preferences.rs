//! `/users/me/preferences`: the theme the signed-in person chose (system, light, dark or custom), their custom theme, the language
//! and the time zone they chose for the admin (issue #109), the size of the text and the font. It is theirs
//! only: there is no id in the path. What is sent is checked before it is stored (a known choice; a custom theme of `#rrggbb`
//! colours for a fixed list of names that passes the contrast minimum).

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, JsonBody};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::users::dto::preferences_wire;
use axum::extract::State;
use axum::routing::get;
use axum::Router;
use headla_core::users::personal::Personal;
use headla_core::users::reading::Reading;
use headla_core::users::theme::{Preferences, ThemeChange};
use headla_core::Caller;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new().route("/me/preferences", get(read).patch(change))
}

/// The preferences as the API shows them.
pub fn preferences_json(p: &Preferences, personal: &Personal, reading: &Reading) -> Value {
    serde_json::to_value(preferences_wire(p, personal, reading)).unwrap_or(Value::Null)
}

#[utoipa::path(get, path = "/users/me/preferences", tag = "users", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::users::Preferences>, description = "The theme the signed-in person chose, their custom theme, the language and the time zone they chose for the admin, the size of the text and the font")))]
pub async fn read(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    answer(&s, &acc).await
}

/// Everything the person chose, as it is stored now.
async fn answer(s: &AppState, acc: &Caller) -> ApiResult<Reply> {
    let p = s.services.users.preferences(acc).await?;
    let personal = s.services.users.personal(acc).await?;
    let reading = s.services.users.reading(acc).await?;
    Ok(Reply::data(preferences_json(&p, &personal, &reading)))
}

#[utoipa::path(patch, path = "/users/me/preferences", tag = "users", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::users::Preferences>, description = "The saved preferences"), (status = 400, description = "An unknown theme, a colour that is not #rrggbb, colours that fail the contrast minimum, a language that is not a language tag, a time zone that is not one, or a text size or font that is not listed")))]
pub async fn change(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    // What is checked first is checked before anything is saved: a bad language, time zone, size or font leaves the theme as it was.
    // The read comes first of all: it refuses whoever is not signed in.
    s.services.users.personal(&acc).await?.change(&b)?;
    let (size, font) = (b.get("text_size"), b.get("font"));
    Reading::default().changed(size, font)?;
    // Each save is only for a body that names what it saves, and writes and logs only that (issues #1031 and #1111).
    if ThemeChange::named_in(&b) {
        s.services.users.set_preferences(&acc, &b).await?;
    }
    if Personal::named_in(&b) {
        s.services.users.set_personal(&acc, &b).await?;
    }
    s.services.users.set_reading(&acc, size, font).await?;
    // Read last, so the answer shows what another request saved in the meantime.
    answer(&s, &acc).await
}
