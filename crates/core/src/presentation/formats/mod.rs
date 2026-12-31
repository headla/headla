//! The formats: how the value of a field is shown in collection tables and relation pickers. A format
//! only changes what is shown; the stored value and the API do not change. One module per format in this
//! folder, each with `pub static ENTRY` of a type that implements `FormatSpec`; the list is generated
//! from the folder (`headla-registry-build`), so a new format is a new file and edits no existing one.
//! "Formatter" is only the developer word for the admin code that applies a format.

use crate::model::FieldType;
use crate::presentation::spec::{FormatRules, FormatSpec};
use crate::registry::Registry;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/formats.rs"));

/// The built-in formats, as a registry of their own.
pub fn builtin() -> Registry<dyn FormatSpec> {
    Registry::new(entries())
}

/// The built-in formats as one shared value, for the checks of the core that have no context.
pub fn shared() -> &'static Registry<dyn FormatSpec> {
    static SHARED: OnceLock<Registry<dyn FormatSpec>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The rules of the built-in formats, as a registry of their own (see [`FormatRules`]).
pub fn rules_builtin() -> Registry<dyn FormatRules> {
    Registry::new(rules())
}

/// The rules of the built-in formats as one shared value. Only the checks of the server call it, so a
/// program that does not (the web admin) does not link the code of the rules.
pub fn rules_shared() -> &'static Registry<dyn FormatRules> {
    static SHARED: OnceLock<Registry<dyn FormatRules>> = OnceLock::new();
    SHARED.get_or_init(rules_builtin)
}

/// What a field of this type gets when no format is set: the format with the highest rank for it
/// (plain when none has one, which a test rules out).
pub fn default_for(field_type: FieldType, has_choices: bool) -> &'static dyn FormatSpec {
    shared()
        .all()
        .iter()
        .copied()
        .filter_map(|f| {
            f.default_rank(field_type, has_choices)
                .map(|rank| (rank, f))
        })
        .max_by_key(|(rank, _)| *rank)
        .map_or(&plain::ENTRY as &dyn FormatSpec, |(_, f)| f)
}

/// The formats that fit a data type, in the order of the data model editor.
pub fn for_type(field_type: FieldType) -> Vec<&'static dyn FormatSpec> {
    shared()
        .all()
        .iter()
        .copied()
        .filter(|f| f.types().contains(&field_type))
        .collect()
}
