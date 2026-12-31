//! Tests that every control option that holds the key of a field is declared (issue #585), so the model answer can drop it when it
//! names a field the caller may not see.
//!
//! The closest test is `registry_tests::the_options_of_an_entry_are_described_once_and_the_description_is_the_one_the_checks_use`;
//! it cannot be extended: `registry_tests.rs` is at 300 lines.

use super::*;
use std::collections::BTreeSet;

/// Does the key of an option say that it holds the key of a field (or several)?
fn names_a_field(key: &str) -> bool {
    key.split('_')
        .any(|word| matches!(word, "field" | "fields" | "follows"))
}

#[test]
fn every_control_option_that_names_a_field_is_declared() {
    let mut declared = Vec::new();
    for c in controls::shared().all() {
        let keys: BTreeSet<&str> = c.options().iter().map(|o| o.key).collect();
        let by_name: BTreeSet<&str> = keys.iter().copied().filter(|k| names_a_field(k)).collect();
        let named: BTreeSet<&str> = c.field_options().into_iter().map(|o| o.key).collect();
        assert_eq!(by_name, named, "control {}", c.id());
        for o in c.field_options() {
            // The model answer reads one key, so a declared option is text; a list of keys needs a rule of its own first.
            let spec = c.options().iter().find(|s| s.key == o.key);
            assert_eq!(
                spec.map(|s| s.kind),
                Some(OptionKind::Text),
                "control {}",
                c.id()
            );
            let with: Vec<&&str> = o.with.iter().filter(|k| !keys.contains(**k)).collect();
            assert!(
                with.is_empty(),
                "control {}: {with:?} are no options",
                c.id()
            );
            declared.push(format!("{}.{}", c.id(), o.key));
        }
    }
    assert_eq!(
        declared,
        [
            "slug.follows",
            "date.set_when_field",
            "datetime.set_when_field"
        ]
    );
    // A format has no way to declare such an option, so none may have one.
    let formats = formats::shared().all().iter().flat_map(|f| f.options());
    let named: Vec<&str> = formats
        .map(|o| o.key)
        .filter(|k| names_a_field(k))
        .collect();
    assert!(named.is_empty(), "{named:?}");
}

#[test]
fn the_name_rule_reads_whole_words() {
    let keys = [
        "follows",
        "set_when_field",
        "fields_shown",
        "fieldset",
        "placeholder",
        "max_length",
    ];
    let named: Vec<bool> = keys.iter().map(|k| names_a_field(k)).collect();
    assert_eq!(named, [true, true, true, false, false, false]);
}
