//! What a project may change of a field every file has (issue #1522). Uploads write these fields, so an option that refuses a value (a unique
//! column, choices, a rule, a formula, …) would stop them. Only the words and the look of such a field change; each other option stays as it
//! is, or goes back to what Headla made it, which is the way out for a project that changed one before this was refused.

use super::system::field_stays;
use super::Field;
use crate::error::{ApiError, ApiResult};
use crate::files::{name, served_types};
use crate::presentation::check_value;
use serde_json::{json, Map, Value};

/// A setting of such a field that a project may change. This is the one list of them: [`check`] refuses every option that none of them
/// writes, and the dialog of the admin shows and sends these and no others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnSetting {
    Label,
    Control,
    Place,
    Width,
    HelpText,
}

impl OwnSetting {
    /// Every one, in the order the dialog shows them.
    pub const ALL: [OwnSetting; 5] = [
        OwnSetting::Label,
        OwnSetting::Control,
        OwnSetting::Place,
        OwnSetting::Width,
        OwnSetting::HelpText,
    ];

    /// The options it writes, as `Field` names them. A control brings its own options, so another control starts without those of the last.
    pub fn options(self) -> &'static [&'static str] {
        match self {
            OwnSetting::Label => &["label"],
            OwnSetting::Control => &["control", "control_options"],
            OwnSetting::Place => &["place"],
            OwnSetting::Width => &["width"],
            OwnSetting::HelpText => &["help_text"],
        }
    }
}

/// May a project change `option`? One that no setting writes is refused, so a new option is refused until a setting names it.
fn is_open(option: &str) -> bool {
    OwnSetting::ALL
        .iter()
        .any(|s| s.options().contains(&option))
}

/// The highest whole number a JSON number holds exactly.
const MOST_NUMBER: i64 = 9_007_199_254_740_991;

/// Refuse the change of `old` to `new`, a field of `collection`, when it is one every file has and the change is of more than its words and
/// its look, or gives it a control that does not take what an upload writes. `made` is the field as Headla makes it.
pub fn check(collection: &str, old: &Field, new: &Field, made: Option<&Field>) -> ApiResult<()> {
    if !field_stays(collection, &new.field) {
        return Ok(());
    }
    let (was, made) = (options(old), made.map(options).unwrap_or_default());
    for (key, value) in &options(new) {
        let known = [was.get(key), made.get(key)].contains(&Some(value));
        if !known && !is_open(key) {
            return Err(ApiError::field(
                key,
                format!(
                    "\"{}\" is a field Headla gives every item of \"{collection}\": its label, help text, control, place and width can be changed, and \"{key}\" cannot.",
                    new.field
                ),
            ));
        }
    }
    check_control(old, new)
}

/// The options of `f` by name, with the format it has when none is chosen, so naming that one is no change.
fn options(f: &Field) -> Map<String, Value> {
    let full = Field {
        format: Some(f.effective_format().id().to_string()),
        format_options: f.format_options_full(),
        ..f.clone()
    };
    match serde_json::to_value(full) {
        Ok(Value::Object(options)) => options,
        _ => Map::new(),
    }
}

/// A new control, or new options of it, keeps every value an upload writes as it is.
fn check_control(old: &Field, new: &Field) -> ApiResult<()> {
    let control = |f: &Field| (f.effective_control().id(), f.control_options_full());
    if control(old) == control(new) {
        return Ok(());
    }
    for value in written(&new.field) {
        if check_value(new, value.clone()).as_ref() != Ok(&value) {
            return Err(ApiError::field(
                "control",
                format!(
                    "The control \"{}\" with these options does not take every value an upload writes to \"{}\".",
                    new.effective_control().id(),
                    new.field
                ),
            ));
        }
    }
    Ok(())
}

/// Values an upload writes to `field`, the hardest of each kind; none for a field whose value the database makes, or that only holds what a
/// person writes.
fn written(field: &str) -> Vec<Value> {
    match field {
        "title" | "filename" => {
            let text = "Tom & Ann, day 1.".chars().cycle().take(name::MOST);
            vec![json!(text.collect::<String>())]
        }
        "type" => served_types().map(Value::from).collect(),
        "size" | "width" | "height" => vec![json!(1), json!(MOST_NUMBER)],
        "checksum" => vec![json!("0a".repeat(32))],
        _ => vec![],
    }
}

#[cfg(test)]
#[path = "own_options_tests.rs"]
mod tests;
