//! The body of `PUT /collections`: the collections in the order they are to stand in the sidebar and the data model list, and
//! where one moves into or out of a folder, the folder it is now in (issue #490).

use serde::{Deserialize, Serialize};

/// One collection of the new order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CollectionPlace {
    pub collection: String,
    /// The folder it is in from now on; empty: on its own; not given: its folder stays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

/// `PUT /collections`: every collection once, first to last.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CollectionOrder {
    pub collections: Vec<CollectionPlace>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closest test: `the_collection_bodies_are_written_as_recorded` in `model_change.rs`, which is at the size limit.
    #[test]
    fn the_order_names_the_folder_only_where_it_changes() {
        let order = CollectionOrder {
            collections: vec![
                CollectionPlace {
                    collection: "posts".into(),
                    group: Some("Writing".into()),
                },
                CollectionPlace {
                    collection: "tags".into(),
                    group: None,
                },
            ],
        };
        let text = serde_json::to_string(&order).unwrap();
        assert_eq!(
            text,
            r#"{"collections":[{"collection":"posts","group":"Writing"},{"collection":"tags"}]}"#
        );
        assert_eq!(
            serde_json::from_str::<CollectionOrder>(&text).unwrap(),
            order
        );
    }
}
