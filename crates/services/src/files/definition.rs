//! The collection `files` (issue #3): one item for each file, with what is known about it. It is a collection like any other, so grants, row
//! policies, the item API, filters, search and relations (a field that holds a file is a many-to-one to it) all apply to it without a rule of their own.
//! The bytes are not in it: `storage` is the unguessable key under which the driver keeps them, made by the database, never written by a request.
//! Its fields are defined in the core (`headla_core::files::definition`), which also knows the help of each.

use crate::model::{CollectionPatch, NewCollection};
pub use headla_core::files::definition::{fields, made};

/// The collection as it is made on a project that has none.
pub fn collection() -> NewCollection {
    NewCollection {
        id_type: "number".into(),
        search_language: String::new(),
        name: headla_core::files::COLLECTION.into(),
        is_single: false,
        icon: "image".into(),
        color: "#0C8599".into(),
        description: "Uploaded files: pictures, documents and more".into(),
        fields: fields(),
    }
}

/// The patch that names the title field.
pub fn titled() -> CollectionPatch {
    CollectionPatch {
        title_field: Some(Some("title".into())),
        ..Default::default()
    }
}

/// Headla's own fields that a request may change on a file that exists (its others are known from the bytes).
pub const EDITABLE: [&str; 3] = ["title", "filename", "description"];

/// Is `key` a fact Headla keeps about a file, which no request changes? A field the project added is none.
pub fn is_fact(key: &str) -> bool {
    headla_core::files::is_own_field(key) && !EDITABLE.contains(&key)
}
