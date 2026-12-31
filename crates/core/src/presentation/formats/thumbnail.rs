//! The `thumbnail` format (issue #3): the picture of the file a many-to-one field to the collection `files` holds, small, in a table cell.

use crate::presentation::entry::prelude::*;

/// The thumbnail: how many pixels across the picture is.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThumbnailOptions {
    pub width: u32,
}

impl Default for ThumbnailOptions {
    fn default() -> Self {
        ThumbnailOptions { width: 80 }
    }
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[option("width", "Width in pixels", OptionKind::Int)];

crate::presentation::entry::format_entry! {
    /// The `thumbnail` format.
    Thumbnail: "thumbnail", order 100,
    meta: ("Thumbnail", "The picture of the file, small, with its name as the text for a screen reader. For a field that points to the collection of files.", "image"),
    types: &[T::M2o],
    rank: |_, _| None,
    normalize: |options, _| normal_with::<ThumbnailOptions>(options, |o| within("width", o.width, 24, 320)),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_width_has_a_default_and_limits() {
        let field = FieldCtx {
            field_type: T::M2o,
            choices: &[],
        };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"width": 80}))
        );
        assert!(ENTRY.normalize(&json!({"width": 320}), &field).is_ok());
        assert!(ENTRY.normalize(&json!({"width": 23}), &field).is_err());
        assert!(ENTRY.normalize(&json!({"width": 321}), &field).is_err());
    }
}
