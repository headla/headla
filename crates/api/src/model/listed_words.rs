//! The words of the model bodies that come from a registry (issue #820): the field types a new field takes and the ID types a
//! collection takes. `headla-wire` does not know the registries of `headla-core`, so it describes these members as text, and
//! this hook of the OpenAPI document lists their words from the registries themselves: a new type is a new file of its
//! registry folder and shows in the document without an edit here. A client that builds a body from the document then never
//! gets "Unknown field type" or a refused ID type (`body_schema_tests` holds that).

use crate::http::openapi::{describe, words};
use headla_core::model::{id_types, types};
use utoipa::openapi::OpenApi;
use utoipa::Modify;

/// The OpenAPI hook that writes the registry words into the model bodies.
#[derive(Debug)]
pub struct RegistryWords;

impl Modify for RegistryWords {
    fn modify(&self, doc: &mut OpenApi) {
        let field_types: Vec<&str> = types::shared().ids().collect();
        let id_types: Vec<&str> = id_types::shared().ids().collect();
        let field_text = "The type of the new field; left out: `string`";
        let new_id = "The ID type of the items; left out: `uuid4`";
        let changed_id = "The ID type of items made from now on: only one with the same kind of key (`uuid4` and `uuid7` switch)";
        for (shape, member, list, text) in [
            ("FieldBody", "type", &field_types, field_text),
            ("NewCollectionMeta", "id_type", &id_types, new_id),
            ("CollectionMetaChange", "id_type", &id_types, changed_id),
        ] {
            describe(doc, shape, member, words(list, text));
        }
    }
}
