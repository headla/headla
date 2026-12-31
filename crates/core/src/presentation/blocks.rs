//! The settings blocks that several controls share (issue #532): an option a control table lists the same way in each
//! (a placeholder, the longest text, the layout of choices), the options of a picker that lists items ([`Listed`]) and the
//! check of a text box ([`check_text`]). A control module takes the block and keeps only what makes it different.

use super::options::{within, Check};
use super::spec::{option, CleanEnv, FieldCtx, OptionKind, OptionSpec};
use super::values::{length, number, several};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::marker::PhantomData;

/// The longest placeholder, in characters.
pub const MAX_PLACEHOLDER_LEN: usize = 200;
/// The longest words for a yes or a no, in characters.
pub const MAX_YES_NO_LEN: usize = 40;

/// The words in a text box while it is empty.
pub const PLACEHOLDER: OptionSpec =
    option("placeholder", "Placeholder", OptionKind::Text).hint("Shown while the field is empty");
/// The lines a text box shows.
pub const ROWS: OptionSpec = option("rows", "Lines", OptionKind::Int);
/// The longest text, in characters.
pub const MAX_LENGTH: OptionSpec =
    option("max_length", "Most characters", OptionKind::Int).hint("No limit");
/// How radio buttons and checkboxes lay out their choices.
pub const LAYOUT: OptionSpec = option("layout", "Layout", OptionKind::Pick(LAYOUTS));
/// A colour of the palette for each choice of a dropdown.
pub const COLORS: OptionSpec = option("colors", "Colour of each choice", OptionKind::Colors);
/// The fewest choices a list of several takes.
pub const FEWEST_CHOICES: OptionSpec = option("min", "Fewest choices", OptionKind::Int);
/// The most choices a list of several takes.
pub const MOST_CHOICES: OptionSpec = option("max", "Most choices", OptionKind::Int);
/// The lowest number of a number box or a slider.
pub const LOWEST: OptionSpec = option("min", "Lowest", OptionKind::Number);
/// The highest number of a number box or a slider.
pub const HIGHEST: OptionSpec = option("max", "Highest", OptionKind::Number);
/// The step a number box or a slider counts in.
pub const STEPS_OF: OptionSpec = option("step", "Count in steps of", OptionKind::Number).hint("1");
/// How many items a picker lists at once.
pub const ITEMS_LISTED: OptionSpec = option("limit", "Items listed at most", OptionKind::Int);
/// How many of the newest files a file or image dialog lists at once.
pub const FILES_LISTED: OptionSpec = option("limit", "Files listed at most", OptionKind::Int);

const LAYOUTS: &[&str] = &["vertical", "horizontal"];

/// How many entries a picker lists: `DEFAULT` when not set, between 1 and `MAX`.
pub trait Limits {
    const DEFAULT: u32;
    const MAX: u32;
}

/// The items of another collection: 200 at most, all 200 when not set.
#[derive(Debug)]
pub struct Items;

impl Limits for Items {
    const DEFAULT: u32 = 200;
    const MAX: u32 = 200;
}

/// The newest files of the media library: 24 when not set, 100 at most.
#[derive(Debug)]
pub struct Files;

impl Limits for Files {
    const DEFAULT: u32 = 24;
    const MAX: u32 = 100;
}

/// The options of a picker that lists entries to choose from: how many at once, within its [`Limits`].
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, bound = "")]
pub struct Listed<L: Limits> {
    pub limit: u32,
    #[serde(skip)]
    limits: PhantomData<L>,
}

impl<L: Limits> Default for Listed<L> {
    fn default() -> Self {
        Listed {
            limit: L::DEFAULT,
            limits: PhantomData,
        }
    }
}

impl<L: Limits> Check for Listed<L> {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        within("limit", self.limit, 1, L::MAX)
    }
}

/// The check of a text box: the placeholder is at most [`MAX_PLACEHOLDER_LEN`] characters, the lines (when the box has them) between 2 and 40,
/// and the longest text (when set) between 1 and `longest`.
pub fn check_text(
    placeholder: &str,
    rows: Option<u32>,
    max_length: Option<u32>,
    longest: u32,
) -> Result<(), String> {
    super::options::short("placeholder", placeholder, MAX_PLACEHOLDER_LEN)?;
    rows.map_or(Ok(()), |n| within("rows", n, 2, 40))?;
    max_length.map_or(Ok(()), |n| within("max_length", n, 1, longest))
}

/// The check of a value of a text box: at most its longest text.
pub fn text_value(
    value: Value,
    options: &Value,
    _: &FieldCtx,
    _: &CleanEnv,
) -> Result<Value, String> {
    length(&value, options).map(|()| value)
}

/// The check of a value of a number box or a slider: between its lowest and its highest.
pub fn number_value(
    value: Value,
    options: &Value,
    _: &FieldCtx,
    _: &CleanEnv,
) -> Result<Value, String> {
    number(&value, options).map(|()| value)
}

/// The check of a list of several choices: each one of the choices of the field, without repeats, as many as the options allow.
pub fn several_value(
    value: Value,
    options: &Value,
    field: &FieldCtx,
    _: &CleanEnv,
) -> Result<Value, String> {
    several(field.choices, &value, options)
}

/// Checks, on the entry itself, a control that lists the newest files of a many-to-one link: it is offered for a link
/// only, never as the default, lists 24 files when not set and takes a limit from 1 to 100 and no other option.
#[cfg(test)]
pub fn assert_lists_files<
    E: crate::presentation::spec::ControlSpec + crate::presentation::spec::ControlRules,
>(
    entry: &E,
) {
    use crate::model::FieldType;
    use serde_json::json;
    let field = FieldCtx {
        field_type: FieldType::M2o,
        choices: &[],
    };
    assert_eq!(entry.types(), &[FieldType::M2o]);
    assert_eq!(entry.default_rank(FieldType::M2o, false), None);
    // It says which collection its link points at, so the field sheet can offer it as a kind (issue #1379).
    assert_eq!(entry.links_to(), Some("files"));
    assert_eq!(
        entry.normalize(&Value::Null, &field),
        Ok(json!({"limit": 24}))
    );
    assert_eq!(
        entry.normalize(&json!({"limit": 100}), &field),
        Ok(json!({"limit": 100}))
    );
    assert!(entry.normalize(&json!({"limit": 0}), &field).is_err());
    assert!(entry.normalize(&json!({"limit": 101}), &field).is_err());
    assert!(entry.normalize(&json!({"other": 1}), &field).is_err());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::FieldType;
    use crate::presentation::options::normal;
    use serde_json::{json, Value};

    #[test]
    fn a_picker_lists_its_default_when_not_set_and_between_one_and_its_most() {
        let field = FieldCtx {
            field_type: FieldType::M2o,
            choices: &[],
        };
        let norm = |v: Value| normal::<Listed<Files>>(&v, &field);
        assert_eq!(norm(Value::Null), Ok(json!({"limit": 24})));
        assert_eq!(norm(json!({"limit": 100})), Ok(json!({"limit": 100})));
        assert!(norm(json!({"limit": 0})).unwrap_err().contains("limit"));
        assert!(norm(json!({"limit": 101})).is_err());
        assert!(norm(json!({"other": 1})).is_err());
    }

    #[test]
    fn a_text_box_checks_its_placeholder_lines_and_longest_text() {
        assert!(check_text("", None, None, 10).is_ok());
        assert!(check_text(&"x".repeat(201), None, None, 10)
            .unwrap_err()
            .contains("placeholder"));
        assert!(check_text("", Some(1), None, 10)
            .unwrap_err()
            .contains("rows is between 2 and 40"));
        assert!(check_text("", Some(40), Some(10), 10).is_ok());
        assert!(check_text("", None, Some(11), 10)
            .unwrap_err()
            .contains("max_length"));
        assert!(check_text("", None, Some(0), 10).is_err());
    }
}
