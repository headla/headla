//! A slug that follows another field (issue #278): a field with the `slug` control and the option `follows` (say `title`) is made from that field as
//! it is typed, until a person has edited it by hand. It is still following while it is empty or is what the other field's last text makes
//! (`slugify`); a slug that is anything else (a slug that was saved, one that was typed) is left alone.

use crate::app::state::FieldInfo;
use crate::util::options::read;
use headla_core::presentation::slug::slugify;

/// The options of the `slug` control.
#[derive(Default)]
struct Options {
    /// The key of the field the slug follows.
    follows: String,
}

headla_wire::json_read!(Options { follows: default });

/// The keys of the fields of `fields` that follow the field `source`: only a slug has the option `follows`, so no control is named here.
pub fn followers(fields: &[FieldInfo], source: &str) -> Vec<String> {
    fields
        .iter()
        .filter(|f| read::<Options>(&f.control_options).follows == source)
        .map(|f| f.field.clone())
        .collect()
}

/// The slug after the field it follows went from `old` to `new` text: the slug of the new text when the slug was still following
/// (`current` is empty or the slug of `old`), None when a person made it their own.
pub fn next(old: &str, new: &str, current: &str) -> Option<String> {
    (current.is_empty() || current == slugify(old)).then(|| slugify(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field(name: &str, control: &str, options: serde_json::Value) -> FieldInfo {
        FieldInfo {
            field: name.into(),
            control: control.into(),
            control_options: options,
            ..FieldInfo::default()
        }
    }

    #[test]
    fn the_slug_fields_that_follow_a_field_are_found_by_their_option() {
        let fields = vec![
            field("title", "text", json!({})),
            field("slug", "slug", json!({"follows": "title"})),
            field("alias", "slug", json!({"follows": "name"})),
            field("loose", "slug", json!({})),
        ];
        assert_eq!(followers(&fields, "title"), ["slug"]);
        assert_eq!(followers(&fields, "name"), ["alias"]);
        assert!(followers(&fields, "body").is_empty());
    }

    #[test]
    fn an_empty_slug_and_the_slug_of_the_last_text_follow_the_next_text() {
        assert_eq!(next("", "H", "").as_deref(), Some("h"));
        assert_eq!(
            next("Hello ", "Hello W", "hello").as_deref(),
            Some("hello-w")
        );
        assert_eq!(
            next("Hello World", "Hello Worl", "hello-world").as_deref(),
            Some("hello-worl")
        );
        assert_eq!(
            next("Hello", "", "hello").as_deref(),
            Some(""),
            "the title cleared clears the slug it made"
        );
    }

    #[test]
    fn a_slug_that_was_saved_or_typed_by_hand_is_left_alone() {
        assert_eq!(
            next(
                "Getting started with headless content",
                "Getting started",
                "getting-started"
            ),
            None
        );
        assert_eq!(next("Hello", "Hello again", "my-own"), None);
    }
}
