//! The look of the admin for each person (issue #124): the choice (follow the system, light, dark or a custom theme), the colour
//! maths and the contrast check shared by the server and the admin, the built-in tokens read from the stylesheet, and the custom
//! theme with its validation.

pub mod change;
pub mod colour;
pub mod custom;
pub mod pairs;
pub mod tokens;

pub use change::ThemeChange;
pub use custom::{Base, CustomTheme, NAMES};

use crate::error::{ApiError, ApiResult};
use serde_json::Value;

/// What a person chose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Choice {
    /// Follow the operating system, live (the default).
    #[default]
    System,
    Light,
    Dark,
    /// Their own colours (`CustomTheme`).
    Custom,
}

impl Choice {
    pub const ALL: [Choice; 4] = [Choice::System, Choice::Light, Choice::Dark, Choice::Custom];

    pub fn id(self) -> &'static str {
        match self {
            Choice::System => "system",
            Choice::Light => "light",
            Choice::Dark => "dark",
            Choice::Custom => "custom",
        }
    }

    pub fn from_id(id: &str) -> Option<Choice> {
        Choice::ALL.into_iter().find(|c| c.id() == id)
    }

    /// The choice a request names; anything but a known word is refused.
    pub fn parse(v: &Value) -> ApiResult<Choice> {
        let id = v.as_str().unwrap_or("");
        Choice::from_id(id).ok_or_else(|| {
            ApiError::field(
                "theme",
                "The theme is \"system\", \"light\", \"dark\" or \"custom\".",
            )
        })
    }
}

/// The theme preferences of one person, as stored: the choice and the custom theme they may have made.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Preferences {
    pub choice: Choice,
    pub custom: Option<CustomTheme>,
}

impl Preferences {
    /// Preferences from a request or from storage: the choice (a known word), the custom theme when there is one (checked: only
    /// `#rrggbb` values of the fixed names, and every pair above its contrast minimum), and a custom choice needs a custom theme.
    pub fn parse(choice: &Value, custom: &Value) -> ApiResult<Preferences> {
        let change = ThemeChange {
            choice: Some(Choice::parse(choice)?),
            custom: Some(CustomTheme::checked(custom)?),
        };
        change.apply(&Preferences::default())
    }

    /// Preferences as the database holds them. A custom theme that no longer passes the checks is left out, and a choice that cannot
    /// be drawn (the custom theme is left out or gone) follows the system; any other choice stays.
    pub fn stored(choice: &str, custom: &Value) -> Preferences {
        let custom = CustomTheme::checked(custom).unwrap_or_default();
        let choice = match Choice::from_id(choice) {
            Some(Choice::Custom) if custom.is_none() => Choice::System,
            known => known.unwrap_or_default(),
        };
        Preferences { choice, custom }
    }

    /// The custom theme as JSON (null when there is none).
    pub fn custom_json(&self) -> Value {
        self.custom
            .as_ref()
            .map_or(Value::Null, CustomTheme::export)
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
