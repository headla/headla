//! The formulas and rules of a model import into a project that has some that are refused by now. In a file of its own, because
//! `import_tests.rs`, whose small exports it uses, is at its size limit.

use super::plan;
use super::tests::{link, many_to_many, text};
use crate::items::rules::Rule;
use crate::model::types::float;
use crate::model::{Collection, Field, Snapshot};

// Closest test: `a_wrong_part_anywhere_plans_nothing` in `import_tests.rs`; it imports into an empty project, and here the project has
// the collection and its rules already.
#[test]
fn a_refused_rule_on_links_stops_an_import_that_adds_its_field_and_not_one_that_finds_it_there() {
    let mut have = many_to_many();
    have[0].fields[2].rules = vec![Rule {
        action: "required".into(),
        when: "true".into(),
        ..Default::default()
    }];
    let project = Snapshot {
        collections: have.clone(),
        ..Default::default()
    };
    have[0].fields.push(text("extra"));
    assert!(plan(&have, &Snapshot::default()).is_err());
    assert!(plan(&have, &project).is_ok_and(|i| i.plan.steps.len() == 1));
    // A link that the project saved with a formula or a `set` rule before issue #1229 stops no import, whatever the export says of it.
    let mut older = many_to_many();
    older[2].fields[1].formula = Some("1".into());
    older[2].fields[2].rules = vec![Rule {
        action: "set".into(),
        when: "true".into(),
        value: Some("1".into()),
        ..Default::default()
    }];
    let project = Snapshot {
        collections: older.clone(),
        ..Default::default()
    };
    for mut export in [many_to_many(), older] {
        assert!(plan(&export, &project).is_ok_and(|i| i.plan.steps.is_empty()));
        export[2].fields.push(text("extra"));
        assert!(plan(&export, &project).is_ok_and(|i| i.plan.steps.len() == 1));
        // A link that the import itself adds is refused, also beside the older ones.
        let mut added = link("reader", "tags");
        added.formula = Some("1".into());
        export[2].fields.push(added);
        let refused = plan(&export, &project).err().map(|e| e.field_errors());
        assert_eq!(refused.unwrap_or_default()[0].field, "reader");
    }
}

// Closest test: the one above; a refused rule is a fault of one field, and a circle takes several fields (issue #1457).
#[test]
fn an_older_circle_stops_an_import_that_makes_all_its_fields_and_not_one_that_finds_one_there() {
    let number = |name| Field::new(name, float::TYPE);
    let mut shipping = number("shipping");
    shipping.rules = vec![Rule {
        action: "set".into(),
        when: "grand > 100".into(),
        value: Some("0".into()),
        ..Default::default()
    }];
    let mut grand = number("grand");
    grand.formula = Some("total + shipping".into());
    let orders = Collection {
        collection: "orders".into(),
        id_type: "number".into(),
        fields: vec![Field::primary_key(), number("total"), shipping, grand],
        ..Default::default()
    };
    let project = |orders: &Collection| Snapshot {
        collections: vec![orders.clone()],
        ..Default::default()
    };
    // Another project has none of it: the whole import is refused, and the refusal names the fields of the circle.
    let refused = |have: &Snapshot| {
        let e = plan(std::slice::from_ref(&orders), have)
            .err()
            .map(|e| e.field_errors());
        e.map(|bad| format!("{}: {}", bad[0].field, bad[0].message))
    };
    let said = "shipping: These formulas and rules read each other in a circle: shipping, grand.";
    assert_eq!(refused(&Snapshot::default()).as_deref(), Some(said));
    // A project that lacks one field of the circle takes the export: its own `grand` stays as it is and reads no `shipping`.
    let mut open = orders.clone();
    open.fields.retain(|f| f.field != "shipping");
    open.fields[2].formula = Some("total + 1".into());
    assert_eq!(refused(&project(&open)), None);
    // One that has the collection but lacks all fields of the circle refuses it, like the empty project.
    open.fields.retain(|f| f.field != "grand");
    assert_eq!(refused(&project(&open)).as_deref(), Some(said));
    // The project that holds the circle takes its own export back, with a new field beside the circle.
    let mut more = orders.clone();
    more.fields.push(number("extra"));
    assert!(plan(&[more], &project(&orders)).is_ok_and(|i| i.plan.steps.len() == 1));
}
