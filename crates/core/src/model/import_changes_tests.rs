//! What an import plan changes, per collection (issue #459): the dialog lists it before the person imports.
//! The closest tests are in `import_tests.rs`, which check the steps of a plan; these check the summary drawn from them, a module of
//! its own, so they have a file of their own (`import_tests.rs` is near its 300-line limit too).

use super::*;
use crate::model::import::plan;
use crate::model::types::{m2m, m2o, string};
use crate::model::{Field, Index, Snapshot};

fn coll(name: &str, label: Option<&str>, fields: Vec<Field>) -> Collection {
    let mut all = vec![Field::primary_key_for("uuid4")];
    all.extend(fields);
    Collection {
        collection: name.into(),
        label: label.map(String::from),
        id_type: "uuid4".into(),
        fields: all,
        ..Default::default()
    }
}

fn link(name: &str, to: &str) -> Field {
    let mut f = Field::new(name, m2o::TYPE);
    f.related_collection = Some(to.into());
    f
}

/// `ev_events` (label "Events") and `ev_people` (label "People") related many-to-many through `ev_events_ev_people`, which has no
/// label, a hidden order field and a unique pair index.
fn export() -> Vec<Collection> {
    let mut guests = Field::new("guests", m2m::TYPE);
    guests.related_collection = Some("ev_people".into());
    guests.junction_collection = Some("ev_events_ev_people".into());
    guests.junction_field = Some("ev_events_id".into());
    guests.related_field = Some("ev_people_id".into());
    let mut order = Field::new("sort", crate::model::types::integer::TYPE);
    order.set_hidden(true);
    let links = vec![
        link("ev_events_id", "ev_events"),
        link("ev_people_id", "ev_people"),
        order,
    ];
    let mut junction = coll("ev_events_ev_people", None, links);
    junction.indexes = vec![Index {
        name: "pair".into(),
        fields: vec!["ev_events_id".into(), "ev_people_id".into()],
        unique: true,
    }];
    let title = Field::new("title", string::TYPE);
    vec![
        coll(
            "ev_events",
            Some("Events"),
            vec![title, Field::new("place", string::TYPE), guests],
        ),
        coll(
            "ev_people",
            Some("People"),
            vec![Field::new("name", string::TYPE)],
        ),
        junction,
    ]
}

fn change(collection: &str, label: &str, made: bool, counts: [usize; 3]) -> Change {
    Change {
        collection: collection.into(),
        label: label.into(),
        made,
        fields: counts[0],
        relations: counts[1],
        indexes: counts[2],
        link: false,
    }
}

#[test]
fn each_collection_is_named_by_its_label_with_what_it_gets() {
    let export = export();
    let import = plan(&export, &Snapshot::default()).expect("planned");
    assert_eq!(
        changes(&import.plan, &export),
        vec![
            change("ev_events", "Events", true, [2, 1, 0]),
            change("ev_people", "People", true, [1, 0, 0]),
            Change {
                link: true,
                ..change("ev_events_ev_people", "Events and People", true, [0, 2, 1])
            },
        ]
    );
}

#[test]
fn a_collection_the_project_has_lists_only_what_it_gets_and_one_with_nothing_new_is_left_out() {
    let export = export();
    let mut events = coll("ev_events", None, vec![]);
    events
        .fields
        .extend(export[0].fields.iter().skip(1).cloned());
    let snap = Snapshot {
        collections: vec![
            coll("ev_people", Some("People"), vec![]),
            export[2].clone(),
            events,
        ],
        ..Default::default()
    };
    let import = plan(&export, &snap).expect("planned");
    assert_eq!(
        changes(&import.plan, &export),
        vec![change("ev_people", "People", false, [1, 0, 0])]
    );
}

/// A collection the project has that gets only a relation, or only an index, is listed; one that gets only a field Headla fills in
/// itself (hidden) is left out; and a blank label names the collection by its key, as words.
/// The closest test is `a_collection_the_project_has_lists_only_what_it_gets_and_one_with_nothing_new_is_left_out` above; its
/// project lacks one plain field only, and these cases need another project and export, so they are a test of their own.
#[test]
fn a_relation_or_an_index_alone_is_listed_and_a_hidden_field_alone_is_not() {
    let mut export = export();
    let before = export.clone();
    export[0].indexes = vec![Index {
        name: "spot".into(),
        fields: vec!["title".into(), "place".into()],
        unique: true,
    }];
    export[1].label = Some("  ".into());
    export[1].fields.push(link("best", "ev_events"));
    let mut junction = before[2].clone();
    junction.fields.retain(|f| f.field != "sort");
    let snap = Snapshot {
        collections: vec![before[0].clone(), before[1].clone(), junction],
        ..Default::default()
    };
    let import = plan(&export, &snap).expect("planned");
    assert_eq!(
        changes(&import.plan, &export),
        vec![
            change("ev_people", "Ev people", false, [0, 1, 0]),
            change("ev_events", "Events", false, [0, 0, 1]),
        ]
    );
}
