//! What changed in the item form since it was loaded or last saved (issue #277): the fields whose text differs from the saved text. A field put
//! back to its saved value is not changed any more. The header counts them, each gets a marker, Save waits for one, and "Discard changes"
//! puts the saved text back.

use crate::app::state::CollectionInfo;
use std::collections::HashMap;

/// The text of a field, where a field that is not in the map is empty.
fn text<'a>(form: &'a HashMap<String, String>, field: &str) -> &'a str {
    form.get(field).map(String::as_str).unwrap_or("")
}

/// The keys of the fields of the form (the ones a person fills in) whose text differs from the saved text, in the order of the form.
pub fn changed(
    info: &CollectionInfo,
    form: &HashMap<String, String>,
    saved: &HashMap<String, String>,
) -> Vec<String> {
    info.fields
        .iter()
        .filter(|f| !f.automatic())
        .filter(|f| text(form, &f.field) != text(saved, &f.field))
        .map(|f| f.field.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::FieldInfo;
    use crate::presentation::shared::draft::form as map;

    fn field(name: &str, kind: &str) -> FieldInfo {
        FieldInfo {
            field: name.into(),
            kind: kind.into(),
            ..FieldInfo::default()
        }
    }

    fn id() -> FieldInfo {
        FieldInfo {
            primary: true,
            ..field("id", "integer")
        }
    }

    fn info() -> CollectionInfo {
        CollectionInfo {
            name: "authors".into(),
            fields: vec![id(), field("name", "string"), field("bio", "text")],
            ..CollectionInfo::default()
        }
    }

    #[test]
    fn an_untouched_form_has_no_changed_field() {
        let saved = map(&[("name", "Mara"), ("bio", "Writes")]);
        assert!(changed(&info(), &saved, &saved).is_empty());
    }

    #[test]
    fn an_edited_field_is_changed_and_a_field_put_back_is_not() {
        let saved = map(&[("name", "Mara"), ("bio", "Writes")]);
        let edited = map(&[("name", "Mara L."), ("bio", "Writes")]);
        assert_eq!(changed(&info(), &edited, &saved), ["name"]);
        assert!(
            changed(&info(), &saved, &saved).is_empty(),
            "back to the saved text"
        );
        let both = map(&[("name", "Mara L."), ("bio", "Writes more")]);
        assert_eq!(changed(&info(), &both, &saved), ["name", "bio"]);
    }

    #[test]
    fn a_field_that_is_missing_counts_as_empty_on_both_sides() {
        let saved = map(&[("name", "Mara")]);
        let form = map(&[("name", "Mara"), ("bio", "")]);
        assert!(changed(&info(), &form, &saved).is_empty());
        assert_eq!(
            changed(&info(), &map(&[("name", "Mara"), ("bio", "x")]), &saved),
            ["bio"]
        );
    }

    #[test]
    fn a_field_nobody_fills_in_is_never_a_change() {
        let saved = map(&[("id", "1")]);
        let form = map(&[("id", "2")]);
        assert!(changed(&info(), &form, &saved).is_empty());
    }
}
