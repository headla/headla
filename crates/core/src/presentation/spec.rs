//! The traits of the two registries of this domain, and what they share: a [`Meta`] for the lists a
//! person reads, [`OptionSpec`]s that describe each option once (the data model editor and the docs read
//! them), the [`FieldCtx`] a check may need and the [`CleanEnv`] that carries the HTML sanitiser as a
//! parameter.

use super::Place;
use crate::model::{Field, FieldType};
use crate::registry::Entry;
use serde_json::Value;

/// What a person reads about an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Meta {
    /// The name in the data model editor.
    pub label: &'static str,
    /// One sentence on what it is for.
    pub description: &'static str,
    /// The name of a Lucide icon.
    pub icon: &'static str,
}

/// The kind of input an option has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    Text,
    /// A whole number.
    Int,
    /// Any number.
    Number,
    /// On or off, and what it is while the option is not set.
    Bool(bool),
    /// One of a list of words.
    Pick(&'static [&'static str]),
    /// Words separated by commas.
    List,
    /// A colour of the palette for each choice of the field.
    Colors,
}

/// One option of a control or a format: its key in the options, its label, its kind of input, an example that its empty
/// input shows ("EUR"; empty for none), a sentence of help under its input (empty for none) and, when it holds the key of another
/// field, the options that go with it ([`FieldOption`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: OptionKind,
    pub hint: &'static str,
    pub note: &'static str,
    pub names_field: Option<&'static [&'static str]>,
    /// The value is a secret (a variable of a log sink): it can come from a file too.
    pub secret: bool,
}

/// A shorter way to write an [`OptionSpec`] in a table.
pub const fn option(key: &'static str, label: &'static str, kind: OptionKind) -> OptionSpec {
    OptionSpec {
        key,
        label,
        kind,
        hint: "",
        note: "",
        names_field: None,
        secret: false,
    }
}

impl OptionSpec {
    /// The same option with an example in its empty input.
    pub const fn hint(self, hint: &'static str) -> OptionSpec {
        OptionSpec { hint, ..self }
    }

    /// The same option with a sentence of help under its input.
    pub const fn note(self, note: &'static str) -> OptionSpec {
        OptionSpec { note, ..self }
    }

    /// The same option holding the key of another field of the same collection, with the options that only mean something with
    /// it (issue #585).
    pub const fn names_field(self, with: &'static [&'static str]) -> OptionSpec {
        OptionSpec {
            names_field: Some(with),
            ..self
        }
    }
}

/// An option of a control that holds the key of another field of the same collection (issue #585), and the options that only mean
/// something with it (the value that field has to become). The model answer leaves them out when that field is hidden from the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldOption {
    pub key: &'static str,
    pub with: &'static [&'static str],
}

/// What the checks may need to know about the field an entry is used for.
#[derive(Debug, Clone, Copy)]
pub struct FieldCtx<'a> {
    pub field_type: FieldType,
    pub choices: &'a [String],
}

impl<'a> FieldCtx<'a> {
    pub fn of(field: &'a Field) -> FieldCtx<'a> {
        FieldCtx {
            field_type: field.field_type,
            choices: &field.choices,
        }
    }
}

/// What a control that changes a value before it is stored needs from outside: the HTML sanitiser
/// (rich text) is a parameter, not a global.
#[derive(Debug, Clone, Copy)]
pub struct CleanEnv {
    pub sanitize_html: fn(&str) -> String,
}

impl Default for CleanEnv {
    fn default() -> Self {
        CleanEnv {
            sanitize_html: crate::items::sanitize_html,
        }
    }
}

/// A control: how the value of a field is edited in the item form. One module per control in
/// `controls/`, each with `pub static ENTRY`.
pub trait ControlSpec: Entry {
    fn meta(&self) -> Meta;

    /// The data types this control can edit.
    fn types(&self) -> &'static [FieldType];

    /// How much this control is the default of a field of this type (the highest rank wins; None: it
    /// is never the default there).
    fn default_rank(&self, field_type: FieldType, has_choices: bool) -> Option<u8>;

    /// Does the control pick from the choices of the field?
    fn needs_choices(&self) -> bool {
        false
    }

    /// Is the stored value a list of words?
    fn is_list(&self) -> bool {
        false
    }

    /// The collection a many-to-one field edited with this control always points at (the media library, `files`, for a picture or a
    /// file), when there is one: the field sheet then offers the control as a kind that makes the field and its link in one step
    /// (issue #1379). None for a control that works with any collection.
    fn links_to(&self) -> Option<&'static str> {
        None
    }

    /// Is the stored value only a time of day, which comes back every day? Its limits then say nothing about the moment of a write.
    fn is_time_of_day(&self) -> bool {
        false
    }

    /// Where the item form puts a field edited with this control when the field names no place of its own: the main column holds what
    /// is written (text, rich text, code, files), the details rail everything else (issue #495).
    fn place(&self) -> Place {
        Place::Details
    }

    /// The options, described once.
    fn options(&self) -> &'static [OptionSpec];

    /// The options that hold the key of another field: the ones its table marks with [`OptionSpec::names_field`] (none by default).
    fn field_options(&self) -> Vec<FieldOption> {
        self.options()
            .iter()
            .filter_map(|o| o.names_field.map(|with| FieldOption { key: o.key, with }))
            .collect()
    }
}

/// The rules of a control that the server enforces: checking and normalising its options when a field
/// is saved, and checking a value that is written. They are a trait of their own, listed apart from the
/// [`ControlSpec`]s (`controls::rules_shared`), so the web admin, which only reads the descriptions,
/// does not carry the code of the checks. Every control also has its [`crate::presentation::ControlScript`].
pub trait ControlRules: crate::presentation::ControlScript {
    /// `options` (null counts as `{}`) checked, with every default filled in.
    fn normalize(&self, options: &Value, field: &FieldCtx) -> Result<Value, String>;

    /// A value written to the field, checked against the (normalised) options; the value to store
    /// (a control may clean it: tags are trimmed and made unique, rich text is sanitised) or what is
    /// wrong, to be read after "Value for field … in collection … ".
    fn check_value(
        &self,
        value: Value,
        _options: &Value,
        _field: &FieldCtx,
        _env: &CleanEnv,
    ) -> Result<Value, String> {
        Ok(value)
    }
}

/// A format: how the value of a field is shown in tables and relation pickers. One module per format
/// in `formats/`, each with `pub static ENTRY`.
pub trait FormatSpec: Entry {
    fn meta(&self) -> Meta;

    /// The data types this format can show.
    fn types(&self) -> &'static [FieldType];

    /// How much this format is the default of a field of this type (the highest rank wins).
    fn default_rank(&self, field_type: FieldType, has_choices: bool) -> Option<u8>;

    /// The options, described once.
    fn options(&self) -> &'static [OptionSpec];
}

/// The rules of a format that the server enforces: checking and normalising its options when a field is
/// saved (see [`ControlRules`] for why they are a trait of their own).
pub trait FormatRules: Entry {
    /// `options` (null counts as `{}`) checked, with every default filled in.
    fn normalize(&self, options: &Value, field: &FieldCtx) -> Result<Value, String>;
}
