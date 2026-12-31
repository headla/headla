//! The controls: how the value of a field is edited in the item form. One module per control in this
//! folder, each with `pub static ENTRY` of a type that implements `ControlSpec`; the list is generated
//! from the folder (`headla-registry-build`), so a new control is a new file and edits no existing one.
//! The product says "controls" everywhere.

use crate::model::FieldType;
use crate::presentation::spec::{ControlRules, ControlSpec};
use crate::registry::Registry;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/controls.rs"));

/// The built-in controls, as a registry of their own.
pub fn builtin() -> Registry<dyn ControlSpec> {
    Registry::new(entries())
}

/// The built-in controls as one shared value, for the checks of the core that have no context.
pub fn shared() -> &'static Registry<dyn ControlSpec> {
    static SHARED: OnceLock<Registry<dyn ControlSpec>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The rules of the built-in controls, as a registry of their own (see [`ControlRules`]).
pub fn rules_builtin() -> Registry<dyn ControlRules> {
    Registry::new(rules())
}

/// The rules of the built-in controls as one shared value. Only the checks of the server call it, so a
/// program that does not (the web admin) does not link the code of the rules.
pub fn rules_shared() -> &'static Registry<dyn ControlRules> {
    static SHARED: OnceLock<Registry<dyn ControlRules>> = OnceLock::new();
    SHARED.get_or_init(rules_builtin)
}

/// What a field of this type gets when no control is set: the control with the highest rank for it
/// (the text control when none has one, which a test rules out).
pub fn default_for(field_type: FieldType, has_choices: bool) -> &'static dyn ControlSpec {
    shared()
        .all()
        .iter()
        .copied()
        .filter_map(|c| {
            c.default_rank(field_type, has_choices)
                .map(|rank| (rank, c))
        })
        .max_by_key(|(rank, _)| *rank)
        .map_or(&text::ENTRY as &dyn ControlSpec, |(_, c)| c)
}

/// The controls that fit a data type, in the order of the data model editor.
pub fn for_type(field_type: FieldType) -> Vec<&'static dyn ControlSpec> {
    shared()
        .all()
        .iter()
        .copied()
        .filter(|c| c.types().contains(&field_type))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest tests: `image::tests` and `file::tests` (through `assert_lists_files`) check the two controls that link; this one checks every other
    // control, where only the default of the trait can answer.
    #[test]
    fn only_the_image_and_file_controls_link_to_a_collection_of_their_own() {
        let links: Vec<(&str, Option<&str>)> = shared()
            .all()
            .iter()
            .map(|c| (c.id(), c.links_to()))
            .filter(|(_, l)| l.is_some())
            .collect();
        assert_eq!(links, [("image", Some("files")), ("file", Some("files"))]);
        assert!(shared()
            .all()
            .iter()
            .any(|c| c.id() == "tags" && c.links_to().is_none()));
    }
}
