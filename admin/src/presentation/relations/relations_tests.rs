//! The relation views of the admin are the relation recipes of the core (issues #197 and #4): the same ids, an entry for each
//! with a sample to show in the gallery, a sentence that says what the relation is, and a fallback for an id nobody knows.

use super::{shared, view};
use headla_core::model::recipes as core;

#[test]
fn the_views_of_the_admin_are_the_relation_recipes_of_the_core() {
    let mine: Vec<&str> = shared().ids().collect();
    let theirs: Vec<&str> = core::shared().ids().collect();
    assert_eq!(mine, theirs);
    assert_eq!(mine, ["m2o", "o2m", "m2m", "o2o"]);
    assert!(shared().duplicate_ids().is_empty());
}

#[test]
fn every_kind_has_a_sample_for_the_gallery_with_targets_to_choose_from() {
    for v in shared().all() {
        let g = v.gallery();
        assert!(!g.info.owner.is_empty() && !g.info.target.is_empty());
        assert!(
            g.targets.len() >= 2,
            "{}: something to choose besides the sample",
            v.id()
        );
        assert!(
            g.targets.iter().any(|(value, _)| *value == g.info.target),
            "{}: the sample target is one of the choices",
            v.id()
        );
    }
    // A sample built from names offers each name as both its value and its label (issue #532).
    let info = crate::presentation::RelationInfo {
        owner: "a".into(),
        target: "b".into(),
        ..Default::default()
    };
    let g = crate::presentation::RelationGallery::new(info.clone(), &["b", "c"]);
    assert_eq!(g.info, info);
    assert_eq!(
        g.targets,
        [("b".into(), "b".into()), ("c".into(), "c".into())]
    );
}

#[test]
fn an_id_that_is_not_known_is_drawn_like_many_to_one() {
    assert_eq!(view("sideways").id(), "m2o");
    for id in ["m2o", "o2m", "m2m", "o2o"] {
        assert_eq!(view(id).id(), id);
    }
}

#[test]
fn every_sample_has_a_sentence_that_names_both_collections() {
    for v in shared().all() {
        let g = v.gallery();
        let said = v.sentence(&g.info);
        assert!(
            said.contains(&g.info.owner) && said.contains(&g.info.target),
            "{}: {said}",
            v.id()
        );
    }
}

#[test]
fn choosing_another_collection_changes_the_sentence() {
    for v in shared().all() {
        let g = v.gallery();
        let other = g
            .targets
            .iter()
            .map(|t| t.0.clone())
            .find(|t| *t != g.info.target && *t != g.info.owner)
            .unwrap_or_default();
        let moved = crate::presentation::RelationInfo {
            target: other.clone(),
            ..g.info.clone()
        };
        let said = v.sentence(&moved);
        assert_ne!(said, v.sentence(&g.info), "{}", v.id());
        assert!(said.contains(&other), "{}: {said}", v.id());
    }
}

#[test]
fn the_one_to_one_form_offers_the_rules_its_kind_allows_and_says_what_is_unique() {
    use crate::presentation::RelationInfo;
    let rules: Vec<String> = headla_core::model::relations::kind("o2o")
        .map(|k| {
            k.delete_rules()
                .iter()
                .map(|r| r.sql().to_string())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(rules, ["SET NULL", "CASCADE", "RESTRICT"]);
    let g = view("o2o").gallery();
    let said = view("o2o").sentence(&g.info);
    assert!(
        said.contains("profiles.member points to members.id and is unique"),
        "{said}"
    );
    let empty = view("o2o").sentence(&RelationInfo {
        owner: "a".into(),
        ..RelationInfo::default()
    });
    assert!(empty.contains("not chosen yet"), "{empty}");
}
