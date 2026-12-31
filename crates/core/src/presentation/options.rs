//! What the typed options of controls and formats have in common: reading the JSON a client sends as a
//! struct (an unknown key, a wrong type or a value out of range is refused with a message that says
//! which), the checks many options need, and the layout of choices.

use super::spec::FieldCtx;
use crate::items::shape_refusal;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A struct of options that can say whether its values are fine.
pub trait Check {
    fn check(&self, field: &FieldCtx) -> Result<(), String>;
}

/// `{}` for a null, else the options as they are.
pub fn object(options: &Value) -> Value {
    if options.is_null() {
        Value::Object(Default::default())
    } else {
        options.clone()
    }
}

/// Parse `options` (null counts as `{}`) as `T`, check it with `check` and give it back as normalised
/// JSON, with every default filled in.
pub fn normal_with<T: DeserializeOwned + Serialize>(
    options: &Value,
    check: impl FnOnce(&T) -> Result<(), String>,
) -> Result<Value, String> {
    let given = object(options);
    if !given.is_object() {
        return Err("The options are an object.".into());
    }
    let parsed: T = serde_json::from_value(given).map_err(|e| shape_refusal(&e))?;
    check(&parsed)?;
    serde_json::to_value(&parsed).map_err(|e| e.to_string())
}

/// [`normal_with`] for a struct that checks itself.
pub fn normal<T: DeserializeOwned + Serialize + Check>(
    options: &Value,
    field: &FieldCtx,
) -> Result<Value, String> {
    normal_with::<T>(options, |parsed| parsed.check(field))
}

pub fn short(label: &str, s: &str, max: usize) -> Result<(), String> {
    if s.chars().count() > max {
        return Err(format!("{label} is at most {max} characters."));
    }
    Ok(())
}

pub fn within<T: PartialOrd + std::fmt::Display>(
    label: &str,
    v: T,
    lo: T,
    hi: T,
) -> Result<(), String> {
    if v < lo || v > hi {
        return Err(format!("{label} is between {lo} and {hi}."));
    }
    Ok(())
}

/// How the choices of radio buttons and checkboxes are laid out.
#[derive(Debug, Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// Choices flow in columns while they fit; "vertical" stacks them, one under the other.
    #[default]
    Horizontal,
    Vertical,
}

/// How many choices may be picked: both limits optional.
pub fn check_count(min: Option<u32>, max: Option<u32>) -> Result<(), String> {
    if matches!((min, max), (Some(lo), Some(hi)) if lo > hi) {
        return Err("min is more than max.".into());
    }
    max.map_or(Ok(()), |n| within("max", n, 1, 1000))
}
