//! The name of the collection a relation points at, in the type list of the data model (issue #995).

use super::*;

// Issue #995 (review). The closest test is the one above; it reads the title of the collection, and this one reads the kind of a field
// that points at it (the data model's list), in the language of the admin.
#[test]
fn a_relation_to_the_files_collection_is_named_in_the_language_of_the_admin() {
    let to = |related: &str| FieldInfo {
        kind: "m2o".into(),
        related: Some(related.into()),
        ..Default::default()
    };
    crate::i18n::set_language("ar");
    let (arabic, own) = (to("files").type_label(), to("site_settings").type_label());
    crate::i18n::set_language("en");
    assert!(
        arabic.contains("الملفات") && !arabic.contains("Files"),
        "{arabic}"
    );
    assert!(
        own.contains("Site Settings") || own.contains("Site settings"),
        "{own}"
    );
    assert_eq!(to("files").type_label(), "Link to Files");
}
