//! A helper of the tests of the core (issue #533): every field type, written out once for the type registry's tests and the
//! tests of the controls and formats, so a list that forgets a type fails in one place.

use super::FieldType;

/// Every field type, written out by hand (the registry's own list is what the tests hold to it).
pub(crate) const ALL: [FieldType; 13] = [
    FieldType::String,
    FieldType::Text,
    FieldType::Integer,
    FieldType::Float,
    FieldType::Boolean,
    FieldType::DateTime,
    FieldType::Json,
    FieldType::Uuid,
    FieldType::M2o,
    FieldType::O2m,
    FieldType::M2m,
    FieldType::O2o,
    FieldType::O2oInverse,
];
