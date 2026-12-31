//! Tests that every entry of the two registries is complete: the ids are the ones stored today, the
//! options are described once and the description is the one the checks use, every type has exactly one
//! default, and every icon is a Lucide icon.

use super::*;
use crate::model::FieldType;
use serde_json::{json, Value};
use std::collections::BTreeSet;

use crate::model::types::fixture_tests::ALL as TYPES;

const CONTROL_IDS: [&str; 25] = [
    "text",
    "slug",
    "long-text",
    "markdown",
    "rich-text",
    "dropdown",
    "dropdown-multiple",
    "radio",
    "checkboxes",
    "toggle",
    "slider",
    "number",
    "color",
    "date",
    "time",
    "datetime",
    "tags",
    "relation",
    "list-picker",
    "tag-picker",
    "linked-item",
    "image",
    "file",
    "user",
    "code",
];

const FORMAT_IDS: [&str; 13] = [
    "plain",
    "badge",
    "yes-no",
    "relative-date",
    "formatted-date",
    "number-with-unit",
    "currency",
    "link",
    "color-swatch",
    "related-item-title",
    "related-items",
    "thumbnail",
    "user-name",
];

#[test]
fn the_ids_are_the_stored_ones_in_the_order_of_the_editor() {
    assert_eq!(controls::shared().ids().collect::<Vec<_>>(), CONTROL_IDS);
    assert_eq!(formats::shared().ids().collect::<Vec<_>>(), FORMAT_IDS);
    assert!(controls::shared().duplicate_ids().is_empty());
    assert!(formats::shared().duplicate_ids().is_empty());
}

#[test]
fn the_rules_registries_list_the_same_entries_as_the_descriptions() {
    assert_eq!(
        controls::rules_shared().ids().collect::<Vec<_>>(),
        CONTROL_IDS
    );
    assert_eq!(
        formats::rules_shared().ids().collect::<Vec<_>>(),
        FORMAT_IDS
    );
}

/// Every control and format: its kind, its id, the options it describes and, when it has rules, the options the checks fill
/// in when none are set.
type Entry = (
    &'static str,
    &'static str,
    &'static [OptionSpec],
    Option<Value>,
);

fn entries() -> Vec<Entry> {
    let field = FieldCtx {
        field_type: FieldType::Json,
        choices: &[],
    };
    let controls = controls::shared().all().iter().map(|c| {
        let rules = controls::rules_shared().get(c.id());
        let normal = rules.map(|r| r.normalize(&Value::Null, &field).unwrap_or_default());
        ("control", c.id(), c.options(), normal)
    });
    let formats = formats::shared().all().iter().map(|f| {
        let rules = formats::rules_shared().get(f.id());
        let normal = rules.map(|r| r.normalize(&Value::Null, &field).unwrap_or_default());
        ("format", f.id(), f.options(), normal)
    });
    controls.chain(formats).collect()
}

#[test]
fn the_options_of_an_entry_are_described_once_and_the_description_is_the_one_the_checks_use() {
    for (kind, id, options, normal) in entries() {
        assert!(normal.is_some(), "{kind} {id} has no rules");
        let normal = normal.unwrap_or_default();
        let keys: BTreeSet<&str> = normal
            .as_object()
            .map_or(BTreeSet::new(), |o| o.keys().map(String::as_str).collect());
        let described: BTreeSet<&str> = options.iter().map(|o| o.key).collect();
        assert_eq!(keys, described, "{kind} {id}");
        assert_eq!(described.len(), options.len(), "{kind} {id}: a key twice");
    }
}

#[test]
fn a_switch_option_says_what_it_is_while_it_is_not_set_and_that_is_the_default_the_checks_fill_in()
{
    let mut switches = 0;
    for (_, id, options, normal) in entries() {
        let normal = normal.unwrap_or_default();
        for spec in options {
            if let OptionKind::Bool(on) = spec.kind {
                switches += 1;
                assert_eq!(normal[spec.key], json!(on), "{id}.{}", spec.key);
            }
        }
    }
    assert_eq!(switches, 8); // The eighth is the user-name format's "Show the email too" (issue #393).
}

#[test]
fn every_type_has_one_default_control_and_one_default_format_that_fit_it() {
    for t in TYPES {
        for has_choices in [false, true] {
            let ranks = |ranked: Vec<Option<u8>>| {
                let best = ranked.iter().flatten().max().copied();
                (
                    best,
                    ranked
                        .iter()
                        .flatten()
                        .filter(|r| Some(**r) == best)
                        .count(),
                )
            };
            let (best, ties) = ranks(
                controls::shared()
                    .all()
                    .iter()
                    .map(|c| c.default_rank(t, has_choices))
                    .collect(),
            );
            assert!(
                best.is_some() && ties == 1,
                "control for {t:?} {has_choices}"
            );
            let (best, ties) = ranks(
                formats::shared()
                    .all()
                    .iter()
                    .map(|f| f.default_rank(t, has_choices))
                    .collect(),
            );
            assert!(
                best.is_some() && ties == 1,
                "format for {t:?} {has_choices}"
            );
            assert!(
                controls::default_for(t, has_choices).types().contains(&t),
                "{t:?}"
            );
            assert!(
                formats::default_for(t, has_choices).types().contains(&t),
                "{t:?}"
            );
        }
    }
}

#[test]
fn an_entry_says_whether_it_picks_from_choices_holds_a_list_or_only_a_time_of_day() {
    let needs: Vec<&str> = controls::shared()
        .all()
        .iter()
        .filter(|c| c.needs_choices())
        .map(|c| c.id())
        .collect();
    assert_eq!(
        needs,
        ["dropdown", "dropdown-multiple", "radio", "checkboxes"]
    );
    let lists: Vec<&str> = controls::shared()
        .all()
        .iter()
        .filter(|c| c.is_list())
        .map(|c| c.id())
        .collect();
    assert_eq!(lists, ["dropdown-multiple", "checkboxes", "tags"]);
    let clocks = controls::shared().all().iter();
    let clocks: Vec<&str> = clocks
        .filter(|c| c.is_time_of_day())
        .map(|c| c.id())
        .collect();
    assert_eq!(clocks, ["time"]);
}

#[test]
fn every_entry_has_a_label_a_description_and_a_lucide_icon() {
    let icons = std::fs::read_to_string(
        headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"))
            .join("../../admin/assets/lucide/icons.json"),
    )
    .ok()
    .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    .unwrap_or_default();
    let known = |icon: &str| icons["icons"].get(icon).is_some();
    let metas = controls::shared().all().iter().map(|c| (c.id(), c.meta()));
    for (id, meta) in metas.chain(formats::shared().all().iter().map(|f| (f.id(), f.meta()))) {
        assert!(
            !meta.label.is_empty() && meta.description.ends_with('.'),
            "{id}"
        );
        assert!(known(meta.icon), "{id}: {} is not a Lucide icon", meta.icon);
    }
    // An option's label is short words, one line in a column of the editor (a switch's words may be longer): an example goes in its hint, never in brackets or
    // as notation such as #rrggbb (issue #249).
    let options = controls::shared().all().iter().flat_map(|c| c.options());
    for o in options.chain(formats::shared().all().iter().flat_map(|f| f.options())) {
        let short = matches!(o.kind, OptionKind::Bool(_)) || o.label.chars().count() <= 40;
        let plain = !o.label.contains(['(', '#', ',']) && short;
        assert!(plain, "{}: {:?}", o.key, o.label);
        let note = o.note.is_empty() || o.note.ends_with('.');
        assert!(note, "{}: {:?}", o.key, o.note);
    }
    // The Control column and the Format column of one field never ask with the same words (issue #249).
    for t in TYPES {
        let control = controls::for_type(t).into_iter().flat_map(|c| c.options());
        let by_control: BTreeSet<_> = control.map(|o| o.label).collect();
        let format = formats::for_type(t).into_iter().flat_map(|f| f.options());
        let by_format: BTreeSet<_> = format.map(|o| o.label).collect();
        let both: Vec<_> = by_control.intersection(&by_format).collect();
        assert!(both.is_empty(), "{t:?}: {both:?}");
    }
}

#[test]
fn an_unknown_id_is_refused_when_a_field_is_saved() {
    let mut f = crate::model::Field::new("x", FieldType::String);
    f.control = Some("sparkle".into());
    let why = |f: &crate::model::Field| match check_field(f) {
        Err(crate::ApiError::Invalid(e)) => format!("{}: {}", e[0].field, e[0].message),
        other => format!("not refused: {other:?}"),
    };
    assert_eq!(why(&f), "control: There is no control \"sparkle\".");
    f.control = None;
    f.format = Some("mosaic".into());
    assert_eq!(why(&f), "format: There is no format \"mosaic\".");
    // A long one is cut (issue #1713).
    let (long, told) = super::support::long_and_told();
    f.format = Some(long.clone());
    assert_eq!(why(&f), format!("format: There is no format \"{told}\"."));
    f.control = Some(long);
    assert_eq!(why(&f), format!("control: There is no control \"{told}\"."));
    f.control = None;
    f.control_options = json!({});
    f.format = None;
    assert!(check_field(&f).is_ok());
}

#[test]
fn a_stored_id_that_is_not_in_the_registry_falls_back_to_the_default_of_the_type() {
    let mut f = crate::model::Field::new("x", FieldType::Boolean);
    f.control = Some("gone".into());
    f.format = Some("gone".into());
    assert_eq!(
        (f.effective_control().id(), f.effective_format().id()),
        ("toggle", "yes-no")
    );
}
