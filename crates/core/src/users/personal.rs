//! What a person chose for how the admin reads to them, beside the theme: the language (issue #21) and the time zone (issue #109).
//! Each is none until chosen (the admin then follows the browser, or for the zone the project's default first). A change names only
//! what it changes; every value it names is checked before anything is kept.

use crate::error::ApiResult;
use serde_json::{Map, Value};

/// The language and the time zone a person chose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Personal {
    /// A language tag such as `ar` (none: the language of the browser).
    pub language: Option<String>,
    /// A zone by its one name such as `Asia/Yangon` (none: the project's default, else the browser's).
    pub time_zone: Option<String>,
}

impl Personal {
    /// Does `body` (a request) name the language or the time zone?
    pub fn named_in(body: &Value) -> bool {
        body.get("language").is_some() || body.get("time_zone").is_some()
    }

    /// These choices after the change `body`: what it names is checked and replaces the choice, what it leaves out stays. A value
    /// that is not a language tag or not a time zone is a problem on its field.
    pub fn change(&self, body: &Value) -> ApiResult<Personal> {
        Ok(PersonalChange::parse(body)?.apply(self))
    }

    /// What `body` changed, as the activity log keeps it: only the names it holds, with the values kept.
    pub fn changed(&self, body: &Value) -> Value {
        let mut out = Map::new();
        if body.get("language").is_some() {
            out.insert("language".into(), Value::from(self.language.clone()));
        }
        if body.get("time_zone").is_some() {
            out.insert("time_zone".into(), Value::from(self.time_zone.clone()));
        }
        Value::Object(out)
    }
}

/// A change of the choices: only what it names (`Some`), each value checked. It is stored column by column, so two changes at once
/// (the language from one card, the zone from another) each keep the other's (review 2 of issue #109).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PersonalChange {
    /// The new language (`Some(None)`: none), when the change names it.
    pub language: Option<Option<String>>,
    /// The new time zone (`Some(None)`: none), when the change names it.
    pub time_zone: Option<Option<String>>,
}

impl PersonalChange {
    /// The change `body` names; a value that is not a language tag or not a time zone is a problem on its field.
    pub fn parse(body: &Value) -> ApiResult<PersonalChange> {
        Ok(PersonalChange {
            language: body
                .get("language")
                .map(super::language::check)
                .transpose()?,
            time_zone: body
                .get("time_zone")
                .map(super::time_zone::check)
                .transpose()?,
        })
    }

    /// The choices `p` after this change.
    pub fn apply(&self, p: &Personal) -> Personal {
        Personal {
            language: self.language.clone().unwrap_or_else(|| p.language.clone()),
            time_zone: self
                .time_zone
                .clone()
                .unwrap_or_else(|| p.time_zone.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    // New: the closest tests, in `language.rs` and `time_zone.rs`, check one value; this module joins two choices.
    use super::*;
    use serde_json::json;

    fn arabic_berlin() -> Personal {
        Personal {
            language: Some("ar".into()),
            time_zone: Some("Europe/Berlin".into()),
        }
    }

    #[test]
    fn a_change_replaces_what_it_names_and_keeps_the_rest() {
        let zone = arabic_berlin()
            .change(&json!({"time_zone": "Asia/Rangoon"}))
            .unwrap();
        assert_eq!(zone.language.as_deref(), Some("ar"));
        assert_eq!(zone.time_zone.as_deref(), Some("Asia/Yangon"));
        let both = arabic_berlin()
            .change(&json!({"language": null, "time_zone": ""}))
            .unwrap();
        assert_eq!(both, Personal::default());
        assert_eq!(
            arabic_berlin().change(&json!({"theme": "dark"})).unwrap(),
            arabic_berlin()
        );
        assert!(Personal::named_in(&json!({"time_zone": null})));
        assert!(!Personal::named_in(&json!({"theme": "dark"})));
    }

    #[test]
    fn a_bad_value_is_a_problem_on_its_field() {
        let field = |body: Value| {
            arabic_berlin().change(&body).unwrap_err().field_errors()[0]
                .field
                .clone()
        };
        assert_eq!(field(json!({"time_zone": "Mars/Base"})), "time_zone");
        assert_eq!(
            field(json!({"language": "ar_EG", "time_zone": "UTC"})),
            "language"
        );
    }

    #[test]
    fn a_change_names_only_what_the_body_names() {
        let zone = PersonalChange::parse(&json!({"time_zone": "Asia/Rangoon"})).unwrap();
        assert_eq!(zone.language, None, "the language is not touched");
        assert_eq!(zone.time_zone, Some(Some("Asia/Yangon".into())));
        let cleared = PersonalChange::parse(&json!({"language": null})).unwrap();
        assert_eq!(cleared.language, Some(None));
        assert_eq!(
            cleared.apply(&arabic_berlin()).time_zone.as_deref(),
            Some("Europe/Berlin")
        );
    }

    #[test]
    fn the_log_keeps_only_what_was_named() {
        let saved = arabic_berlin();
        assert_eq!(
            saved.changed(&json!({"time_zone": "x"})),
            json!({"time_zone": "Europe/Berlin"})
        );
        assert_eq!(
            Personal::default().changed(&json!({"language": "x", "time_zone": "y"})),
            json!({"language": null, "time_zone": null})
        );
    }
}
