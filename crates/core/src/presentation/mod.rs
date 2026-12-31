//! Presentation: the two settings of a field that say how it looks, next to its data type (issue #1).
//!
//! * a **control** is how the value is edited in the item form (`controls/`, one module per control);
//! * a **format** is how the value is shown in tables and relation pickers (`formats/`, one module per
//!   format).
//!
//! Both are registries (`crate::registry`): a trait, one module per entry, one generated list, so a new
//! control or format is a new file. Each entry holds its typed options, their checks, its defaults and
//! its tests, and describes its options once ([`OptionSpec`]). A field stores only the id of its control
//! and of its format; both come from the data type when nothing is set, so a new field works without any
//! setup. What is set is checked when a field is saved ([`check_field`]): the id has to be in the
//! registry and fit the data type, a control that picks from a list needs choices, and the options are
//! typed structs with ranges, so an invalid option is refused and the stored options are always
//! complete. A value written to the field is checked against its control too ([`check_value`]).

mod blocks;
mod check;
pub mod controls;
mod dates;
mod entry;
mod env;
pub mod formats;
mod options;
mod palette;
mod place;
pub mod script;
pub mod slug;
mod spec;
mod values;
mod width;

pub use check::{check_field, check_value, check_value_with};
pub use controls::code::LANGUAGES;
pub use dates::DEFAULT_STEP;
pub use env::FormatEnv;
pub use formats::link::LINK_PREFIXES;
pub use palette::{check_colors, is_hex_color, PALETTE};
pub use place::Place;
pub use script::ControlScript;
pub use spec::{
    option, CleanEnv, ControlRules, ControlSpec, FieldCtx, FieldOption, FormatRules, FormatSpec,
    Meta, OptionKind, OptionSpec,
};
pub use width::Width;

#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod field_option_tests;
#[cfg(test)]
mod option_limits_tests;
#[cfg(test)]
mod registry_tests;
#[cfg(test)]
mod support;
#[cfg(test)]
mod value_tests;
