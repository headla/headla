//! Where the item form puts a field (issue #495): the main column holds what is written, the details rail holds the rest.

use serde::{Deserialize, Serialize};

/// The area of the item form a field stands in on a wide window. A control gives each field a place (`ControlSpec::place`) and a field may
/// say otherwise (`Field::place`); on a narrow window the rail stands under the main column.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// The writing column: a title, a body, rich text, code, files.
    #[default]
    Main,
    /// The rail on the right: status, author, dates, toggles, tags and read-only values.
    Details,
}

impl Place {
    /// The word of the API and of the database.
    pub fn api_name(self) -> &'static str {
        match self {
            Place::Main => "main",
            Place::Details => "details",
        }
    }

    /// The place named by an API word; None for any other text.
    pub fn from_api(name: &str) -> Option<Place> {
        match name {
            "main" => Some(Place::Main),
            "details" => Some(Place::Details),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Field, FieldType};
    use crate::presentation::controls;
    use serde_json::json;

    // The closest test is `registry_tests::the_ids_are_the_stored_ones_in_the_order_of_the_editor`; it cannot be extended, because it lists
    // the ids of the registries, and this asks each control where its field goes in the item form (issue #495).
    #[test]
    fn a_control_puts_its_field_in_the_main_column_or_the_details_rail_and_the_field_may_say_otherwise(
    ) {
        // The fields that hold what is written stand in the main column; every other control is a detail of the item.
        let main = [
            "text",
            "slug",
            "long-text",
            "markdown",
            "rich-text",
            "code",
            "image",
            "file",
        ];
        assert!(controls::shared().ids().count() >= 25);
        for id in controls::shared().ids() {
            let want = if main.contains(&id) {
                Place::Main
            } else {
                Place::Details
            };
            let got = controls::shared().get(id).map(|c| c.place());
            assert_eq!(got, Some(want), "the place of the control {id}");
        }
        let mut f = Field::new("status", FieldType::String);
        f.control = Some("dropdown".into());
        assert_eq!(f.effective_place(), Place::Details);
        f.place = Some(Place::Main);
        assert_eq!(
            f.effective_place(),
            Place::Main,
            "the field's own place wins"
        );
        // The words of the API.
        assert_eq!(
            (Place::Main.api_name(), Place::Details.api_name()),
            ("main", "details")
        );
        assert_eq!(Place::from_api("main"), Some(Place::Main));
        assert_eq!(Place::from_api("details"), Some(Place::Details));
        assert_eq!(Place::from_api("side"), None);
        assert_eq!(serde_json::to_value(Place::Main).ok(), Some(json!("main")));
    }
}
