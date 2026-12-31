//! The plan of a model import (issue #459), checked against small exports: each collection keeps its ID type (none is a number),
//! relations and indexes come after every collection they need, a collection of another ID type is kept and reported, and a wrong
//! part plans nothing.

use super::*;
use crate::model::recipes::m2m::LINK_ORDER;
use crate::model::types::{m2m, m2o, string, uuid};

fn coll(name: &str, id_type: &str, fields: Vec<Field>) -> Collection {
    let mut all = vec![Field::primary_key_for(if id_type.is_empty() {
        "number"
    } else {
        id_type
    })];
    all.extend(fields);
    Collection {
        collection: name.into(),
        id_type: id_type.into(),
        fields: all,
        ..Default::default()
    }
}

pub(super) fn text(name: &str) -> Field {
    Field::new(name, string::TYPE)
}

pub(super) fn link(name: &str, to: &str) -> Field {
    let mut f = Field::new(name, m2o::TYPE);
    f.related_collection = Some(to.into());
    f
}

/// `posts` and `tags` related many-to-many through `posts_tags`, with the field `tags` on `posts` and the unique pair index.
pub(super) fn many_to_many() -> Vec<Collection> {
    let mut tags = Field::new("tags", m2m::TYPE);
    tags.related_collection = Some("tags".into());
    tags.junction_collection = Some("posts_tags".into());
    tags.junction_field = Some("posts_id".into());
    tags.related_field = Some("tags_id".into());
    let mut order = Field::new(LINK_ORDER, uuid::TYPE);
    order.set_hidden(true);
    let pair = vec!["posts_id".to_string(), "tags_id".to_string()];
    let mut junction = coll(
        "posts_tags",
        "uuid4",
        vec![link("posts_id", "posts"), link("tags_id", "tags"), order],
    );
    junction.indexes = vec![Index {
        name: "anything".into(),
        fields: pair,
        unique: true,
    }];
    vec![
        coll("posts", "uuid7", vec![text("title"), tags]),
        coll("tags", "", vec![text("name")]),
        junction,
    ]
}

fn created(plan: &Plan) -> Vec<(String, String, Vec<String>)> {
    plan.steps
        .iter()
        .filter_map(|s| match s {
            Step::CreateCollection(c) => Some((
                c.collection.clone(),
                c.id_type.clone(),
                c.fields.iter().map(|f| f.field.clone()).collect(),
            )),
            _ => None,
        })
        .collect()
}

fn position(plan: &Plan, wanted: impl Fn(&Step) -> bool) -> usize {
    plan.steps.iter().position(wanted).unwrap_or(usize::MAX)
}

#[test]
fn each_collection_keeps_its_id_type_and_one_without_is_a_number() {
    let import = plan(&many_to_many(), &Snapshot::default()).expect("planned");
    let made = created(&import.plan);
    assert_eq!(
        made,
        vec![
            (
                "posts".into(),
                "uuid7".into(),
                vec!["id".into(), "title".into()]
            ),
            (
                "tags".into(),
                "number".into(),
                vec!["id".into(), "name".into()]
            ),
            (
                "posts_tags".into(),
                "uuid4".into(),
                vec!["id".into(), LINK_ORDER.into()]
            ),
        ]
    );
    assert!(import.kept.is_empty());
    let Some(Step::CreateCollection(posts)) = import.plan.steps.first() else {
        panic!("the first step makes posts");
    };
    assert_eq!(
        posts.fields[0].field_type,
        uuid::TYPE,
        "a uuid7 key is a UUID"
    );
}

#[test]
fn relations_and_indexes_come_after_the_collections_and_the_fields_keep_their_order() {
    let import = plan(&many_to_many(), &Snapshot::default()).expect("planned");
    let steps = &import.plan.steps;
    let added = |name: &str| {
        position(
            &import.plan,
            |s| matches!(s, Step::AddField { field, .. } if field.field == name),
        )
    };
    let creates = steps
        .iter()
        .filter(|s| matches!(s, Step::CreateCollection(_)))
        .count();
    assert!(added("posts_id") >= creates && added("tags_id") >= creates);
    assert!(
        added("tags") > added("posts_id") && added("tags") > added("tags_id"),
        "a field with no column comes after its links"
    );
    let Some(Step::AddField { field, .. }) = steps.get(added("posts_id")) else {
        panic!("posts_id is added");
    };
    assert_eq!(
        field.related_key,
        Some(crate::model::key_kinds::uuid::kind()),
        "a link to posts holds UUIDs"
    );
    the_pair_index_comes_after_its_links(&import.plan, added("tags_id"));
    let orders = orders(steps);
    assert!(orders.contains(&(
        "posts_tags".into(),
        vec![
            "id".into(),
            "posts_id".into(),
            "tags_id".into(),
            LINK_ORDER.into()
        ]
    )));
    assert!(orders.contains(&(
        "posts".into(),
        vec!["id".into(), "title".into(), "tags".into()]
    )));
}

/// The unique pair index of the junction is made after the link `after`, under the name the project gives it.
fn the_pair_index_comes_after_its_links(plan: &Plan, after: usize) {
    let steps = &plan.steps;
    let index = position(plan, |s| matches!(s, Step::AddIndex { .. }));
    assert!(index > after && index < steps.len());
    let Some(Step::AddIndex { collection, index }) = steps.get(index) else {
        panic!("the pair index is made");
    };
    assert_eq!(collection, "posts_tags");
    assert!(index.unique);
    assert_eq!(
        index.name,
        crate::model::index::index_name("posts_tags", &index.fields)
    );
}

/// The orders of fields the plan sets, by collection.
fn orders(steps: &[Step]) -> Vec<(String, Vec<String>)> {
    steps
        .iter()
        .filter_map(|s| match s {
            Step::OrderFields { collection, order } => Some((collection.clone(), order.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_collection_of_another_id_type_is_reported_and_one_that_exists_gets_only_what_it_lacks() {
    let pair = |unique: bool| Index {
        name: "any".into(),
        fields: vec!["body".into(), "mood".into()],
        unique,
    };
    // An index the project already has as the export has it is neither made nor reported.
    let same = Index {
        name: "mood".into(),
        fields: vec!["mood".into()],
        unique: false,
    };
    let mut have_notes = coll("notes", "number", vec![text("body"), text("mood")]);
    have_notes.indexes = vec![pair(false), same.clone()];
    let snap = Snapshot {
        collections: vec![coll("tags", "uuid4", vec![]), have_notes],
        ..Default::default()
    };
    let mut notes = coll(
        "notes",
        "number",
        vec![text("body"), text("mood"), text("tone")],
    );
    // The export makes the pair unique where the project has a plain index on it: reported, not silently dropped.
    notes.indexes = vec![pair(true), same];
    let export = vec![coll("tags", "number", vec![text("name")]), notes];
    let import = plan(&export, &snap).expect("planned");
    assert_eq!(import.kept.len(), 2, "{:?}", import.kept);
    assert_eq!(import.kept[0].collection, "tags");
    assert!(
        import.kept[0].reason.contains("uuid4") && import.kept[0].reason.contains("number"),
        "{}",
        import.kept[0].reason
    );
    assert_eq!(import.kept[1].collection, "notes");
    assert!(
        import.kept[1].reason.contains("unique") && import.kept[1].reason.contains("body, mood"),
        "{}",
        import.kept[1].reason
    );
    assert!(!import
        .plan
        .steps
        .iter()
        .any(|s| matches!(s, Step::AddIndex { .. })));
    assert!(created(&import.plan).is_empty());
    let names: Vec<String> = import
        .plan
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::AddField {
                collection, field, ..
            } => Some(format!("{collection}.{}", field.field)),
            _ => None,
        })
        .collect();
    assert_eq!(names, vec!["notes.tone".to_string()]);
}

#[test]
fn a_wrong_part_anywhere_plans_nothing() {
    let mut bad_name = many_to_many();
    bad_name.push(coll("Bad Name", "", vec![]));
    assert!(plan(&bad_name, &Snapshot::default()).is_err());
    let mut lost = many_to_many();
    lost.push(coll("comments", "", vec![link("post", "nowhere")]));
    assert!(plan(&lost, &Snapshot::default()).is_err());
    let mut odd = many_to_many();
    odd.push(coll("odd", "uuid9", vec![]));
    assert!(plan(&odd, &Snapshot::default()).is_err());
    // A single item can't have a key a person types (issue #1015); a generated key is fine.
    let single = |id_type: &str| {
        let mut one = coll("about", id_type, vec![text("title")]);
        one.is_single = true;
        plan(&[one], &Snapshot::default())
    };
    let refused = single("text").err().map(|e| e.field_errors());
    let refused = refused.unwrap_or_default();
    assert_eq!(refused[0].field, "is_single");
    // An export holds many collections: the message says which one to put right (issue #1089).
    assert!(refused[0].message.contains("\"about\""), "{refused:?}");
    assert!(single("number").is_ok() && single("uuid7").is_ok());
    let reserved = vec![coll("users", "", vec![])];
    assert!(plan(&reserved, &Snapshot::default()).is_err());
    // The files of an export are made again in a project that lost them (issue #1378).
    let files = vec![coll("files", "", vec![])];
    assert!(plan(&files, &Snapshot::default()).is_ok());
    // A formula that reads a field that is not there, or two that read each other, is refused like any other wrong part.
    let mut formula = text("t");
    formula.formula = Some("nope + 1".into());
    assert!(plan(&[coll("f", "", vec![formula])], &Snapshot::default()).is_err());
    // So is a link that a formula would give its key (issue #1229).
    let mut author = link("author", "people");
    author.formula = Some("1".into());
    let export = [coll("people", "", vec![]), coll("posts", "", vec![author])];
    let refused = plan(&export, &Snapshot::default()).err();
    let refused = refused.map(|e| e.field_errors()).unwrap_or_default();
    assert_eq!(refused[0].field, "author");
    assert!(refused[0].message.starts_with("Only a field that holds"));
}
