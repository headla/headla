//! A change of the theme preferences (issue #1111): only what a request names is checked, stored and logged. The choice and the custom
//! theme are two columns, so two changes at once (the choice from one tab, the colours from another) each keep the other's.

use super::{Choice, CustomTheme, Preferences};
use crate::error::{ApiError, ApiResult};
use serde_json::{Map, Value};

/// What a request changes of the theme preferences, each value checked; what it leaves out (`None`) stays.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ThemeChange {
    /// The new choice, when the change names it.
    pub choice: Option<Choice>,
    /// The new custom theme (`Some(None)`: it is removed), when the change names it.
    pub custom: Option<Option<CustomTheme>>,
}

impl ThemeChange {
    /// Does `body` (a request) name the choice or the custom theme?
    pub fn named_in(body: &Value) -> bool {
        body.get("theme").is_some() || body.get("custom_theme").is_some()
    }

    /// The change `body` names: a choice that is no known word, or a custom theme that is not `#rrggbb` values of the fixed names
    /// or fails a contrast minimum, is refused.
    pub fn parse(body: &Value) -> ApiResult<ThemeChange> {
        Ok(ThemeChange {
            choice: body.get("theme").map(Choice::parse).transpose()?,
            custom: body
                .get("custom_theme")
                .map(CustomTheme::checked)
                .transpose()?,
        })
    }

    /// The preferences `p` after this change. The choice "custom" is refused when no custom theme is left for it.
    pub fn apply(&self, p: &Preferences) -> ApiResult<Preferences> {
        let choice = self.choice.unwrap_or(p.choice);
        let custom = self.custom.clone().unwrap_or_else(|| p.custom.clone());
        if choice == Choice::Custom && custom.is_none() {
            return Err(ApiError::field(
                "custom_theme",
                "A custom theme needs its colours.",
            ));
        }
        Ok(Preferences { choice, custom })
    }

    /// What this change names, with the values it stores, as the activity log keeps it.
    pub fn named(&self) -> Value {
        let mut out = Map::new();
        if let Some(choice) = self.choice {
            out.insert("theme".into(), Value::from(choice.id()));
        }
        if let Some(custom) = &self.custom {
            let colours = custom.as_ref().map_or(Value::Null, CustomTheme::export);
            out.insert("custom_theme".into(), colours);
        }
        Value::Object(out)
    }
}

#[cfg(test)]
#[path = "change_tests.rs"]
mod tests;
