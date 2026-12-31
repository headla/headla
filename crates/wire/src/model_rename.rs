//! The answer of a rename (`POST /collections/{collection}/rename`, `POST /fields/{collection}/{field}/rename`): what it
//! touches, and the collection or field it made, as the typed shape of `model` (review of #718, #829). `model` names these
//! too, so a reader finds them beside the other model answers.

use crate::model::{Collection, Field};
use crate::read::{FromJson, ReadError};
use serde::Serialize;
use serde_json::Value;

/// What a rename touches, in words, as lists of lines.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Impact {
    pub relations: Vec<String>,
    pub grants: Vec<String>,
    pub column_grants: Vec<String>,
    pub row_policies: Vec<String>,
    pub other: Vec<String>,
}

/// The renamed collection or field, as `/collections` and `/fields` show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(untagged)]
pub enum RenamedItem {
    Collection(Box<Collection>),
    Field(Box<Field>),
}

/// The answer of a rename: what it touches, and the renamed item once it is made (nothing while only asked, or when the caller
/// may not see the renamed field).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Renamed {
    pub impact: Impact,
    pub made: Option<RenamedItem>,
}

impl FromJson for RenamedItem {
    /// A field names its `field`; a collection does not.
    fn from_json(v: &Value) -> Result<RenamedItem, ReadError> {
        if v.get("field").is_some() {
            Field::from_json(v).map(|f| RenamedItem::Field(Box::new(f)))
        } else {
            Collection::from_json(v).map(|c| RenamedItem::Collection(Box::new(c)))
        }
    }
}

impl crate::read::Field for RenamedItem {
    fn read(at: Option<&Value>) -> Result<RenamedItem, ReadError> {
        match at {
            Some(v) => RenamedItem::from_json(v),
            None => Err(crate::read::missing()),
        }
    }
}

crate::json_read!(Impact {
    relations: default,
    grants: default,
    column_grants: default,
    row_policies: default,
    other: default
});

crate::json_read!(Renamed {
    impact,
    made: default
});
