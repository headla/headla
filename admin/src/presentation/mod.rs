//! Presentation, the admin half: how the value of a field is edited (controls) and shown (formats).
//!
//! Relation kinds have a view too (`relations/`: the form that defines a relation and its diagram). All three are registries, like their descriptions in `headla-core` (`headla_core::presentation`): one
//! module per entry in `controls/` and `formats/`, each with `pub static ENTRY` of a type that
//! implements [`ControlView`] or [`FormatView`], and one list generated from the folder (`build.rs`), so
//! a new control or format is a new module here and edits no existing file. The ids are the ones of the
//! core; a test holds the two lists together. The options editor of the data model page is built from
//! the `OptionSpec`s of the core (`options/`), so no option table is written twice. What the entries
//! share (the form around an editor, the readers of options, the pure parts of formats) is in `shared/`, and the names they
//! import in `prelude`.

pub mod controls;
pub mod formats;
pub mod options;
pub mod prelude;
mod registry;
pub mod relations;
pub mod shared;

pub use registry::{
    Cell, ControlView, DefineCtx, FormatView, Gallery, RelationGallery, RelationInfo, RelationView,
};

#[cfg(test)]
mod registry_tests;
