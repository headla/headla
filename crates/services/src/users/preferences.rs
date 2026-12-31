//! UserService for the look of the admin: each person reads and saves their own theme preferences, and only their own (there is no
//! id in the call: it is the signed-in person). What is saved is checked first (`ThemeChange::parse`): a known choice, and a custom
//! theme of `#rrggbb` colours that passes the contrast minimum. The language and the time zone (issue #109) are saved the same way.

use crate::users::UserService;
use headla_core::users::personal::{Personal, PersonalChange};
use headla_core::users::reading::Reading;
use headla_core::users::theme::{Preferences, ThemeChange};
use headla_core::*;
use serde_json::{json, Value};

impl UserService {
    /// The theme preferences of the signed-in person.
    pub async fn preferences(&self, acc: &Caller) -> ApiResult<Preferences> {
        let id = acc.user.clone().ok_or_else(ApiError::forbidden)?;
        self.users.preferences(&id).await
    }

    /// Save the choice and the custom theme `body` names (JSON null removes the custom theme); what it leaves out is neither written
    /// nor logged, so a change of the other one made at the same moment stays (issue #1111).
    pub async fn set_preferences(&self, acc: &Caller, body: &Value) -> ApiResult<()> {
        let id = acc.user.clone().ok_or_else(ApiError::forbidden)?;
        let change = ThemeChange::parse(body)?;
        let mut audit = Audit::new(acc, "update", "users", id.clone());
        audit.after = Some(change.named());
        self.users.set_preferences(&id, &change, audit).await
    }

    /// The size of the text and the font the signed-in person chose (the default of both until they choose).
    pub async fn reading(&self, acc: &Caller) -> ApiResult<Reading> {
        let id = acc.user.clone().ok_or_else(ApiError::forbidden)?;
        self.users.reading(&id).await
    }

    /// Save the size of the text and the font of the signed-in person; one left out (`None`) stays. A word that is not listed is a
    /// problem on its field and nothing is stored or logged. The answer is what is saved.
    pub async fn set_reading(
        &self,
        acc: &Caller,
        text_size: Option<&Value>,
        font: Option<&Value>,
    ) -> ApiResult<Reading> {
        let id = acc.user.clone().ok_or_else(ApiError::forbidden)?;
        let current = self.users.reading(&id).await?;
        let wanted = current.changed(text_size, font)?;
        let mut audit = Audit::new(acc, "update", "users", id.clone());
        // Only the words the request names are written and logged: a request for the font never puts back (or logs) a size that
        // another request set meanwhile.
        let named = |v: Option<&Value>, word: &str| v.map(|_| word.to_string());
        let (size, font_word) = (
            named(text_size, &wanted.text_size),
            named(font, &wanted.font),
        );
        let mut after = serde_json::Map::new();
        if let Some(s) = &size {
            after.insert("text_size".into(), json!(s));
        }
        if let Some(f) = &font_word {
            after.insert("font".into(), json!(f));
        }
        audit.after = Some(Value::Object(after));
        self.users
            .set_reading(&id, size.as_deref(), font_word.as_deref(), audit)
            .await
    }

    /// The language and the time zone the signed-in person chose (each none until chosen).
    pub async fn personal(&self, acc: &Caller) -> ApiResult<Personal> {
        let id = acc.user.clone().ok_or_else(ApiError::forbidden)?;
        self.users.personal(&id).await
    }

    /// The locale a search of the caller reads a typed day in (issue #292): the one the request names, else the language the signed-in person
    /// chose; none for a caller who is no person or chose none. A language that cannot be read leaves the search without one (it still finds
    /// the days that cannot be mixed up), so a search never fails on it; the error is logged with the request, so the reason is on record.
    pub async fn search_locale(&self, acc: &Caller, asked: Option<String>) -> Option<String> {
        if asked.is_some() {
            return asked;
        }
        let id = acc.user.as_deref()?;
        match self.users.personal(id).await {
            Ok(personal) => personal.language,
            Err(e) => {
                tracing::warn!(
                    user = id,
                    request = acc.request.as_deref().unwrap_or(""),
                    error = %e,
                    "could not read the chosen language; the search reads typed days in no order"
                );
                None
            }
        }
    }

    /// Save the language and the time zone `body` names (JSON null or an empty text: none); what it leaves out stays. Every value
    /// is checked first: a language that is not a tag or a zone that is not one is a problem on its field, and nothing is stored.
    /// An old zone name is kept as the zone it links to (`Asia/Rangoon` as `Asia/Yangon`). The answer is what was saved.
    pub async fn set_personal(&self, acc: &Caller, body: &Value) -> ApiResult<Personal> {
        let id = acc.user.clone().ok_or_else(ApiError::forbidden)?;
        // Only what the body names is written, column by column (review 2 of issue #109): no read first, so a change of the zone
        // made at the same moment as one of the language keeps both.
        let change = PersonalChange::parse(body)?;
        let mut audit = Audit::new(acc, "update", "users", id.clone());
        audit.after = Some(change.apply(&Personal::default()).changed(body));
        self.users.set_personal(&id, &change, audit).await
    }

    /// The language the signed-in person chose for the admin (none: the language of the browser).
    pub async fn language(&self, acc: &Caller) -> ApiResult<Option<String>> {
        Ok(self.personal(acc).await?.language)
    }

    /// Save the language of the signed-in person (JSON null or an empty text: follow the browser); the answer is what was saved.
    pub async fn set_language(&self, acc: &Caller, language: &Value) -> ApiResult<Option<String>> {
        let body = json!({ "language": language });
        Ok(self.set_personal(acc, &body).await?.language)
    }
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "reading_tests.rs"]
mod reading_tests;
