//! How much of a row of the item form a field takes (issue #284): all of it, or half, so two fields stand side by side. A third comes later.

use serde::{Deserialize, Serialize};

/// The width of a field in the writing column of the item form. On a phone every field is one full-width block whatever it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Width {
    /// The whole row.
    Full,
    /// Half a row: the next half-width field stands beside it.
    Half,
}

impl Width {
    /// The word of the API and of the database.
    pub fn api_name(self) -> &'static str {
        match self {
            Width::Full => "full",
            Width::Half => "half",
        }
    }

    /// The width named by an API word; None for any other text.
    pub fn from_api(name: &str) -> Option<Width> {
        match name {
            "full" => Some(Width::Full),
            "half" => Some(Width::Half),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Field, FieldType};

    // The closest test is `a_control_puts_its_field_in_the_main_column_or_the_details_rail_and_the_field_may_say_otherwise` (place.rs); it
    // cannot be extended, because it asks each control for a place and a width has no control default: none means "as its control is".
    #[test]
    fn the_width_words_are_the_stored_ones_and_a_new_field_has_no_layout_of_its_own() {
        assert_eq!(
            (Width::Full.api_name(), Width::Half.api_name()),
            ("full", "half")
        );
        for w in [Width::Full, Width::Half] {
            assert_eq!(Width::from_api(w.api_name()), Some(w));
        }
        for bad in ["third", "", "Half", "wide"] {
            assert_eq!(Width::from_api(bad), None, "{bad}");
        }
        let f = Field::new("title", FieldType::String);
        assert!(f.width.is_none() && f.section.is_none() && !f.collapsible);
        let json = serde_json::to_value(&f).expect("a field is written as JSON");
        let back: Field = serde_json::from_value(json).expect("a field reads back");
        assert_eq!((back.width, back.collapsible), (None, false));
        let old: Field =
            serde_json::from_str(r#"{"field":"a","type":"string"}"#).expect("an old model reads");
        assert!(
            old.width.is_none() && old.section.is_none(),
            "a model written before #284 reads back"
        );
    }
}
