//! Every control has a script the self-test can follow (issue #270): what it stores is JSON, its selectors name the field, the field it
//! is tried on fits it, and every check it leaves out says why.
//!
//! A file of its own: the closest tests, `registry_tests.rs`, check every entry of the registry the same way, but that file is at 298
//! lines.

use super::*;
use crate::presentation::controls;
use std::collections::BTreeSet;

fn scripts() -> Vec<(&'static str, Script)> {
    controls::rules_shared()
        .all()
        .iter()
        .map(|c| (c.id(), c.script()))
        .collect()
}

fn acts(s: &Script) -> Vec<Act> {
    [s.first.acts, s.second.acts, s.keys.acts, s.clear].concat()
}

#[test]
fn every_control_has_a_script() {
    assert_eq!(scripts().len(), controls::shared().all().len());
}

#[test]
fn what_a_script_stores_is_json() {
    for (id, s) in scripts() {
        for sample in [s.first, s.second, s.keys] {
            for form in sample.stored.split('|') {
                let read: Result<serde_json::Value, _> = serde_json::from_str(form);
                assert!(read.is_ok(), "{id}: {form:?} is not JSON");
            }
        }
        let options: Result<serde_json::Value, _> = serde_json::from_str(s.options);
        assert!(
            options.is_ok_and(|o| o.is_object()),
            "{id}: the options are not an object"
        );
    }
}

#[test]
fn the_selectors_of_a_script_name_the_field() {
    for (id, s) in scripts() {
        assert!(s.shows.contains("{id}"), "{id}: shows {:?}", s.shows);
        assert!(
            s.entry.is_empty() || s.entry.contains("{id}"),
            "{id}: entry {:?}",
            s.entry
        );
        for (entry, text) in s.wrong_texts() {
            assert!(
                entry.contains("{id}") && !text.is_empty(),
                "{id}: {text:?} in {entry:?}"
            );
        }
        for act in acts(&s) {
            if let Act::Pick(_, words) = act {
                assert!(!words.trim().is_empty(), "{id}: a pick with no words");
            }
            if let Act::Click(sel) | Act::Pick(sel, _) = act {
                assert!(
                    sel.contains("{id}")
                        || sel.starts_with(".popover")
                        || sel.starts_with("[role=dialog]"),
                    "{id}: a click on {sel:?}"
                );
            }
        }
    }
}

#[test]
fn the_field_of_a_script_fits_the_control() {
    for c in controls::rules_shared().all() {
        let t = match c.script().setup {
            Setup::Field(t) | Setup::Person(t) => t,
            Setup::Related(_) | Setup::Files => continue,
        };
        assert!(c.types().contains(&t), "{}: tried on a {t:?} field", c.id());
    }
}

#[test]
fn a_check_left_out_says_why_once() {
    for (id, s) in scripts() {
        let mut seen = BTreeSet::new();
        for (check, why) in s.skip {
            assert!(
                why.split_whitespace().count() >= 3,
                "{id}: no reason to leave out {check}"
            );
            assert!(seen.insert(*check), "{id}: {check} is left out twice");
        }
        assert_eq!(s.skipped("no-such-check"), None);
    }
}

#[test]
fn a_box_is_what_the_paste_check_pastes_into() {
    let s = Script::typed(
        Setup::Field(crate::model::FieldType::String),
        BOX,
        Typed(
            &[Act::Type("ab"), Act::Key("Enter"), Act::Type("c")],
            "abc",
            "\"abc\"",
        ),
        Typed(&[Act::Type("d")], "d", "\"d\""),
    );
    assert_eq!(s.typed_text(), "abc");
    assert_eq!(s.keys, s.second);
    assert_eq!(s.skipped("invalid"), None);
    let s = s.skip(&[("invalid", "any text is a value")]);
    assert_eq!(s.skipped("invalid"), Some("any text is a value"));
    assert!(
        !s.range && s.range().range,
        "only a script that says so is a scale"
    );
    let s = s
        .invalid(&["4-2", "250"])
        .options("{\"max\": 100}")
        .shows("[data-testid={id}-name]");
    assert_eq!(s.wrong_texts(), [(BOX, "4-2"), (BOX, "250")]);
    let time = "[data-testid={id}-time]";
    let two = Script {
        invalid_in: &[("[data-testid={id}-time]", "25:00")],
        ..s
    };
    assert_eq!(
        two.wrong_texts(),
        [(BOX, "4-2"), (BOX, "250"), (time, "25:00")]
    );
    assert_eq!(s.options, "{\"max\": 100}");
    assert_eq!((s.shows, s.entry), ("[data-testid={id}-name]", BOX));
}
