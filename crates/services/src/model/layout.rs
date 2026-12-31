//! The layout of a field in the item form: its width and its section heading (issue #284).

use super::patch::FieldPatch;
use headla_core::*;
use serde_json::Value;

/// The width of a field in the item form: `full` or `half`, or null for the width its control needs (issue #284).
pub fn check_width(width: &Value) -> ApiResult<Option<Width>> {
    let bad = || ApiError::field("width", "A width is \"full\" or \"half\".");
    match width {
        Value::Null => Ok(None),
        Value::String(name) => Width::from_api(name).map(Some).ok_or_else(bad),
        _ => Err(bad()),
    }
}

/// A section heading: text of at most 80 characters with no control characters; null or empty is none (issue #284).
pub fn check_section(section: &Value) -> ApiResult<Option<String>> {
    let bad = || {
        ApiError::field(
            "section",
            format!("A section heading is text of at most {MAX_SECTION_LEN} characters."),
        )
    };
    match section {
        Value::Null => Ok(None),
        Value::String(text) => {
            let text = text.trim();
            if text.chars().count() > MAX_SECTION_LEN || text.chars().any(char::is_control) {
                return Err(bad());
            }
            Ok(Some(text.to_string()).filter(|t| !t.is_empty()))
        }
        _ => Err(bad()),
    }
}

/// The width and the section of the field (issue #284). A section folds only under a heading: asking for it with none is refused, and
/// taking the heading away takes the fold with it.
pub fn apply(f: &mut Field, p: &FieldPatch) -> ApiResult<()> {
    if let Some(width) = &p.width {
        f.width = check_width(width)?;
    }
    if let Some(section) = &p.section {
        f.section = check_section(section)?;
    }
    if f.section.is_none() {
        if p.collapsible == Some(true) {
            return Err(ApiError::field(
                "collapsible",
                "A section folds only under a heading.",
            ));
        }
        f.collapsible = false;
    } else if let Some(fold) = p.collapsible {
        f.collapsible = fold;
    }
    Ok(())
}

#[cfg(test)]
#[path = "patch_layout_tests.rs"]
mod tests;
