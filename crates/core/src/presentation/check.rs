//! What a field says about its presentation (the control and format that are set, else the ones its type
//! gives), and the checks when a field is saved or a value is written to it. The rules of each control
//! and format are in its own module; this only looks the entry up in the registry and asks it. The checks
//! use the rules registries (`controls::rules_shared`), which the web admin never reaches.

use super::options::object;
use super::spec::{CleanEnv, ControlSpec, FieldCtx, FormatSpec};
use super::{controls, formats, Place};
use crate::error::{ApiError, ApiResult};
use crate::items::told;
use crate::model::Field;
use serde_json::Value;

impl Field {
    /// The control of the field: the one that is set, else the user picker for a field that points at the users, else the one its type gives (also when the id
    /// that is set is not in the registry: saving such a field is refused by [`check_field`]).
    pub fn effective_control(&self) -> &'static dyn ControlSpec {
        self.control
            .as_deref()
            .and_then(|id| controls::shared().get(id))
            .or_else(|| crate::users::link::control_of(self))
            .unwrap_or_else(|| controls::default_for(self.field_type, !self.choices.is_empty()))
    }

    /// Where the item form puts the field: the place it names, else the place of its control (issue #495).
    pub fn effective_place(&self) -> Place {
        self.place
            .unwrap_or_else(|| self.effective_control().place())
    }

    /// The format of the field: the one that is set, else the person's name for a field that points at the users, else the one its type gives.
    pub fn effective_format(&self) -> &'static dyn FormatSpec {
        self.format
            .as_deref()
            .and_then(|id| formats::shared().get(id))
            .or_else(|| crate::users::link::format_of(self))
            .unwrap_or_else(|| formats::default_for(self.field_type, !self.choices.is_empty()))
    }

    /// The options of the control with every default filled in (what the API sends).
    pub fn control_options_full(&self) -> Value {
        normalize_control(self.effective_control().id(), &self.control_options, self)
            .unwrap_or_else(|_| Value::Object(Default::default()))
    }

    /// The options of the format with every default filled in (what the API sends).
    pub fn format_options_full(&self) -> Value {
        normalize_format(self.effective_format().id(), &self.format_options, self)
            .unwrap_or_else(|_| Value::Object(Default::default()))
    }
}

/// The options of the control `id` of `f` checked, with defaults filled in.
fn normalize_control(id: &str, options: &Value, f: &Field) -> Result<Value, String> {
    match controls::rules_shared().get(id) {
        Some(rules) => rules.normalize(&object(options), &FieldCtx::of(f)),
        None => Ok(object(options)),
    }
}

/// The options of the format `id` of `f` checked, with defaults filled in.
fn normalize_format(id: &str, options: &Value, f: &Field) -> Result<Value, String> {
    match formats::rules_shared().get(id) {
        Some(rules) => rules.normalize(&object(options), &FieldCtx::of(f)),
        None => Ok(object(options)),
    }
}

fn names<'a>(list: impl Iterator<Item = &'a str>) -> String {
    list.collect::<Vec<_>>().join(", ")
}

/// The control of `f` checked against the registry, its type and its choices, with its options
/// normalised.
fn check_control(f: &Field) -> ApiResult<Value> {
    if let Some(id) = f
        .control
        .as_deref()
        .filter(|id| controls::shared().get(id).is_none())
    {
        return Err(ApiError::field(
            "control",
            format!("There is no control \"{}\".", told(id)),
        ));
    }
    let control = f.effective_control();
    if f.control.is_some() && !control.types().contains(&f.field_type) {
        return Err(ApiError::field(
            "control",
            format!(
                "The control \"{}\" does not fit the type \"{}\"; use one of: {}.",
                control.id(),
                f.field_type.api_name(),
                names(controls::for_type(f.field_type).into_iter().map(|c| c.id())),
            ),
        ));
    }
    if control.needs_choices() && f.choices.is_empty() {
        return Err(ApiError::field(
            "control",
            format!(
                "The control \"{}\" picks from choices; add some.",
                control.id()
            ),
        ));
    }
    normalize_control(control.id(), &f.control_options, f)
        .map_err(|e| ApiError::field("control_options", e))
}

/// The format of `f` checked against the registry and its type, with its options normalised.
fn check_format(f: &Field) -> ApiResult<Value> {
    if let Some(id) = f
        .format
        .as_deref()
        .filter(|id| formats::shared().get(id).is_none())
    {
        return Err(ApiError::field(
            "format",
            format!("There is no format \"{}\".", told(id)),
        ));
    }
    let format = f.effective_format();
    if f.format.is_some() && !format.types().contains(&f.field_type) {
        return Err(ApiError::field(
            "format",
            format!(
                "The format \"{}\" does not fit the type \"{}\"; use one of: {}.",
                format.id(),
                f.field_type.api_name(),
                names(formats::for_type(f.field_type).into_iter().map(|x| x.id())),
            ),
        ));
    }
    normalize_format(format.id(), &f.format_options, f)
        .map_err(|e| ApiError::field("format_options", e))
}

/// The field with its control and format checked and their options normalised, or the first thing that
/// is wrong, as a problem on `control`, `control_options`, `format` or `format_options`.
pub fn check_field(f: &Field) -> ApiResult<Field> {
    let mut out = f.clone();
    out.control_options = check_control(f)?;
    out.format_options = check_format(f)?;
    Ok(out)
}

/// Check `v` (already converted to the type of the field) for the control of `f`, with the standard
/// sanitiser; the value to store, or what is wrong, to be read after
/// "Value for field … in collection … ".
pub fn check_value(f: &Field, v: Value) -> Result<Value, String> {
    check_value_with(f, v, &CleanEnv::default())
}

/// [`check_value`] with the sanitiser (and whatever else a control cleans with) passed in.
pub fn check_value_with(f: &Field, v: Value, env: &CleanEnv) -> Result<Value, String> {
    match controls::rules_shared().get(f.effective_control().id()) {
        Some(rules) => rules.check_value(v, &f.control_options_full(), &FieldCtx::of(f), env),
        None => Ok(v),
    }
}
