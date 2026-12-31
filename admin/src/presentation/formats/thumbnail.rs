//! The `thumbnail` format (admin half): the picture of the file a field that points to the collection of files holds, small, in a table cell. The
//! picture is fetched with the sign-in token like every other; a file that is not a picture shows the icon of a file.

use crate::components::icons::lucide::Lucide;
use crate::features::files::AssetImage;
use crate::presentation::shared::{plain_cell, spoken};
use crate::presentation::{Cell, FormatView, Gallery};
use dioxus::prelude::*;
use serde_json::Value;

/// The key of the file a cell holds: the key itself, or an item that came expanded (an object with its `id`).
fn file_id(v: &Value) -> Option<i64> {
    v.as_i64()
        .or_else(|| v.get("id").and_then(Value::as_i64))
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// Is the file known to be something other than a picture (an expanded item says its type)?
fn known_not_to_be_a_picture(v: &Value) -> bool {
    v.get("type")
        .and_then(Value::as_str)
        .is_some_and(|t| !t.starts_with("image/"))
}

/// How many pixels across the picture is asked for.
fn width_of(options: &Value) -> u32 {
    options
        .get("width")
        .and_then(Value::as_u64)
        .and_then(|w| u32::try_from(w).ok())
        .map_or(80, |w| w.clamp(24, 320))
}

headla_core::registry_entry! {
    /// The view of the `thumbnail` format.
    Thumbnail: "thumbnail"
}

impl FormatView for Thumbnail {
    fn cell(&self, c: &Cell) -> Element {
        let Some(id) = file_id(c.v) else {
            return plain_cell(c);
        };
        let alt = self.title(c);
        if known_not_to_be_a_picture(c.v) {
            return rsx! { span { class: "thumb-cell", role: "img", "aria-label": "{alt}", Lucide { name: "file".to_string(), size: 22 } } };
        }
        let width = width_of(&c.f.format_options);
        rsx! { span { class: "thumb-cell", AssetImage { id, alt, width } } }
    }

    fn title(&self, c: &Cell) -> String {
        ["filename", "title"]
            .iter()
            .find_map(|k| {
                c.v.get(k)
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
            })
            .map_or_else(|| spoken(c), String::from)
    }

    fn gallery(&self) -> Gallery {
        // A file that is not a picture, so the sample asks the server for nothing.
        Gallery::format(
            "thumbnail",
            "m2o",
            serde_json::json!({"id": 1, "filename": "sample.pdf", "type": "application/pdf"}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_key_is_found_in_a_number_a_text_or_an_expanded_item() {
        assert_eq!(file_id(&json!(5)), Some(5));
        assert_eq!(file_id(&json!(" 7 ")), Some(7));
        assert_eq!(file_id(&json!({"id": 9, "filename": "a.png"})), Some(9));
        assert_eq!(file_id(&json!({"filename": "a.png"})), None);
        assert_eq!(file_id(&json!(true)), None);
    }

    #[test]
    fn only_a_type_that_is_not_an_image_turns_the_picture_into_an_icon() {
        assert!(known_not_to_be_a_picture(&json!({"id": 1, "type": "application/pdf"})));
        assert!(!known_not_to_be_a_picture(&json!({"id": 1, "type": "image/png"})));
        assert!(!known_not_to_be_a_picture(&json!(1)), "not known: the picture is tried");
    }

    #[test]
    fn the_width_option_gives_the_width() {
        assert_eq!(width_of(&json!({"width": 160})), 160);
        assert_eq!(width_of(&json!({"width": 5})), 24);
        assert_eq!(width_of(&json!({})), 80);
    }
}
