//! What the views of the relation recipes share (issue #4): the sentence a screen reader hears for each kind of relation, the
//! diagram of a link (a field that points at the id of another collection) and of a junction, and the select that chooses
//! the other collection. The sentences are pure and tested; the pictures are boxes and a Lucide arrow.

use crate::components::{icons, SelectField};
use crate::i18n::{isolate, t};
use crate::presentation::{DefineCtx, RelationInfo};
use dioxus::prelude::*;
use headla_core::model::recipes::m2m::{junction_key, link_key};

/// `articles.author points to authors.id`.
pub fn many_to_one_sentence(r: &RelationInfo) -> String {
    if r.target.is_empty() {
        t!(
            "shared-relation-does-not-point-at-collection",
            owner = isolate(&r.owner),
            field = isolate(&r.field)
        )
    } else {
        t!(
            "shared-relation-points-to-id",
            owner = isolate(&r.owner),
            field = isolate(&r.field),
            target = isolate(&r.target)
        )
    }
}

/// One item of `owner` has many items of `target`, each of which holds the id of its one.
pub fn one_to_many_sentence(r: &RelationInfo) -> String {
    match (r.target.is_empty(), r.field.is_empty()) {
        (true, _) => t!(
            "shared-relation-has-many-items-of-collection",
            owner = isolate(&r.owner)
        ),
        (false, true) => t!(
            "shared-relation-will-point-back-at-id",
            target = isolate(&r.target),
            owner = isolate(&r.owner)
        ),
        (false, false) => t!(
            "shared-relation-points-to-id-so-one",
            target = isolate(&r.target),
            field = isolate(&r.field),
            owner = isolate(&r.owner)
        ),
    }
}

/// `profiles.member points to members.id and is unique`: each item of one has one item of the other, at most.
pub fn one_to_one_sentence(r: &RelationInfo) -> String {
    match (r.target.is_empty(), r.field.is_empty()) {
        (true, _) => t!(
            "shared-relation-is-linked-to-one-item",
            owner = isolate(&r.owner)
        ),
        (false, true) => t!(
            "shared-relation-will-hold-id-of-one",
            owner = isolate(&r.owner),
            target = isolate(&r.target)
        ),
        (false, false) => t!(
            "shared-relation-points-to-id-and-is",
            owner = isolate(&r.owner),
            field = isolate(&r.field),
            target = isolate(&r.target)
        ),
    }
}

/// The name the junction of a many-to-many has when none is typed.
pub fn default_junction(r: &RelationInfo) -> String {
    if r.junction_default.is_empty() {
        junction_key(&r.owner, &r.target, |_| None)
    } else {
        r.junction_default.clone()
    }
}

/// `articles and tags are linked through articles_tags`.
pub fn many_to_many_sentence(r: &RelationInfo) -> String {
    if r.target.is_empty() {
        return t!(
            "shared-relation-choose-collection-to-link-with",
            owner = isolate(&r.owner)
        );
    }
    let junction = if r.junction.is_empty() {
        default_junction(r)
    } else {
        r.junction.clone()
    };
    t!(
        "shared-relation-and-are-linked-through-which",
        owner = isolate(&r.owner),
        target = isolate(&r.target),
        junction = isolate(&junction),
        owner_field = isolate(&link_key(&r.owner)),
        target_field = isolate(&link_key(&r.target))
    )
}

/// A collection and one field in a box.
#[component]
fn Block(name: String, field: String) -> Element {
    rsx! {
        div { class: "rel-box", "aria-hidden": "true",
            div { class: "rel-name", "{name}" }
            div { class: "rel-field mono", "{field}" }
        }
    }
}

#[component]
fn Arrow() -> Element {
    rsx! { span { class: "rel-arrow", "aria-hidden": "true", {icons::icon("arrow-right", 18)} } }
}

fn shown(name: &str) -> String {
    if name.is_empty() {
        "?".to_string()
    } else {
        name.to_string()
    }
}

/// `from.field -> to.id`: a field of one collection that points at the id of another.
#[component]
pub fn LinkDiagram(from: String, field: String, to: String, sentence: String) -> Element {
    rsx! {
        div { class: "rel-diagram", role: "img", "aria-label": "{sentence}", "data-testid": "relation-diagram", "data-sentence": "{sentence}",
            Block { name: shown(&from), field }
            Arrow {}
            Block { name: shown(&to), field: "id" }
        }
    }
}

/// `left.id <- junction -> right.id`: a collection that holds one row for each link.
#[component]
pub fn JunctionDiagram(left: String, junction: String, right: String, sentence: String) -> Element {
    let (a, b) = (link_key(&left), link_key(&shown(&right)));
    rsx! {
        div { class: "rel-diagram", role: "img", "aria-label": "{sentence}", "data-testid": "relation-diagram", "data-sentence": "{sentence}",
            Block { name: left, field: "id" }
            span { class: "rel-arrow", "aria-hidden": "true", {icons::icon("arrow-left", 18)} }
            div { class: "rel-box", "aria-hidden": "true",
                div { class: "rel-name", "{junction}" }
                div { class: "rel-field mono", "{a}" }
                div { class: "rel-field mono", "{b}" }
            }
            Arrow {}
            Block { name: shown(&right), field: "id" }
        }
    }
}

/// The select of the form `c` that chooses the other collection: a choice changes the target of its draft (issue #532: the
/// recipes draw it the same way, with their own label and description).
pub fn target_select(c: &DefineCtx, label: String, description: String) -> Element {
    let (draft, onchange) = (c.draft.clone(), c.onchange);
    rsx! {
        TargetSelect {
            label,
            description,
            targets: c.targets.clone(),
            value: c.draft.target.clone(),
            testid: c.testid.clone(),
            onchange: move |target: String| onchange.call(RelationInfo { target, ..draft.clone() }),
        }
    }
}

/// The select that chooses the other collection of a relation.
#[component]
pub fn TargetSelect(
    label: String,
    description: String,
    targets: Vec<(String, String)>,
    value: String,
    testid: String,
    onchange: EventHandler<String>,
) -> Element {
    rsx! {
        SelectField { label, value, options: targets, required: true, description, testid: "{testid}", onchange }
    }
}

#[cfg(test)]
#[path = "relation_tests.rs"]
mod tests;
