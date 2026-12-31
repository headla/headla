//! How a person likes to read the admin (issue #269): the size of the text and the font. Both are saved with the account like the
//! theme. A size scales the root size of the page (every size of the admin is relative to it); a font is the face of the text. Only
//! the words listed here are accepted, so nothing a person sends can reach a stylesheet.

use crate::error::{ApiError, ApiResult};
use serde_json::Value;

/// The sizes of the text as (id, percent of the default size). The first is the smallest, `default` is 100.
pub const TEXT_SIZES: [(&str, u32); 4] = [
    ("small", 90),
    ("default", 100),
    ("large", 115),
    ("larger", 130),
];

/// The fonts of the text: `default` (the font of the system) and `atkinson` (Atkinson Hyperlegible, a face made to be easy to tell letters apart).
pub const FONTS: [&str; 2] = ["default", "atkinson"];

/// The id of the size and of the font a person who never chose has.
pub const DEFAULT: &str = "default";

/// What a person chose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub text_size: String,
    pub font: String,
}

impl Default for Reading {
    fn default() -> Reading {
        Reading {
            text_size: DEFAULT.into(),
            font: DEFAULT.into(),
        }
    }
}

/// The percent of a size id, when it is one.
pub fn percent(id: &str) -> Option<u32> {
    TEXT_SIZES.iter().find(|(i, _)| *i == id).map(|(_, p)| *p)
}

impl Reading {
    /// This choice with the words given replacing its own (a word left out stays): what a save of only one of the two leaves stored.
    pub fn with(&self, text_size: Option<&str>, font: Option<&str>) -> Reading {
        Reading {
            text_size: text_size.map_or_else(|| self.text_size.clone(), str::to_string),
            font: font.map_or_else(|| self.font.clone(), str::to_string),
        }
    }

    /// The choice after a request: a size or a font left out (`None`) stays as it is, one that is not a listed word is a problem on
    /// its own field and nothing is changed.
    pub fn changed(&self, text_size: Option<&Value>, font: Option<&Value>) -> ApiResult<Reading> {
        let text_size = match text_size {
            None => self.text_size.clone(),
            Some(v) => word(v, "text_size", &sizes())?,
        };
        let font = match font {
            None => self.font.clone(),
            Some(v) => word(v, "font", &FONTS)?,
        };
        Ok(Reading { text_size, font })
    }
}

fn sizes() -> Vec<&'static str> {
    TEXT_SIZES.iter().map(|(id, _)| *id).collect()
}

/// `v` as one of the `allowed` words, else a problem on `field` that lists them.
fn word(v: &Value, field: &str, allowed: &[&str]) -> ApiResult<String> {
    match v.as_str() {
        Some(s) if allowed.contains(&s) => Ok(s.to_string()),
        _ => Err(ApiError::field(
            field,
            format!(
                "The {} is one of: {}.",
                field.replace('_', " "),
                allowed.join(", ")
            ),
        )),
    }
}

#[cfg(test)]
#[path = "reading_tests.rs"]
mod tests;
