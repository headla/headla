//! The data model: collections, fields, field types, names and the
//! schema snapshot that access decisions read.

pub mod aliases;
mod collection;
mod field;
mod held;
pub mod id_types;
pub mod import;
pub mod import_changes;
pub mod index;
pub mod key_kinds;
mod names;
pub mod nested;
pub mod own_options;
pub mod recipes;
pub mod relation_only;
pub mod relations;
pub mod rename;
pub mod resources;
mod snapshot;
pub mod system;
pub mod type_support;
pub mod types;

pub use aliases::{AliasKind, KeyAlias};
pub use collection::{title_case, Collection};
pub use field::{parse_choices, set_link_keys, Field, AUTO_KINDS};
pub use index::Index;
pub use names::{
    check_collection_name, check_new_field, check_system_collection, valid_identifier,
    MAX_FOLDER_LEN, MAX_KEY_LEN, MAX_LABEL_LEN, MAX_NOUN_LEN, MAX_SECTION_LEN,
};
pub use snapshot::{Holder, Snapshot};
pub use types::FieldType;
