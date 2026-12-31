//! The form of a relation recipe in the field sheet: its own fields (the target, the junction, the alias, ...), the sketch and the sentence that
//! say what it makes.

use super::field_editor::{edit, FieldDraft};
use super::field_kinds::choice;
use crate::app::state::Schema;
use crate::i18n::t;
use crate::presentation::relations;
use crate::presentation::{DefineCtx, RelationInfo};
use dioxus::prelude::*;
use headla_core::model::recipes;
use headla_core::model::recipes::m2m::junction_key;

/// The key the junction of `owner` and `target` gets when none is typed, as the server gives it (issue #1857).
fn junction_default(schema: &Schema, owner: &str, target: &str) -> String {
    junction_key(owner, target, |key| {
        let c = schema.collection(key)?;
        let [a, b] = c.junction_links()?.map(|f| f.related.clone());
        Some([a?, b?])
    })
}

/// The targets to choose from: every collection, or only the one that the kind picked fixes (Image and File link to the media library, so
/// the field cannot be pointed at another collection while its control is `image` or `file`).
fn target_choices(schema: &Schema, d: &FieldDraft) -> Vec<(String, String)> {
    if let Some(fixed) = choice(&d.picked).and_then(|c| c.links_to) {
        let title = schema
            .collection(&fixed)
            .map_or_else(|| headla_core::title_case(&fixed), |c| c.title());
        return vec![(fixed, title)];
    }
    let mut targets = vec![(String::new(), t!("common-choose").to_string())];
    targets.extend(
        schema
            .collections
            .iter()
            .map(|c| (c.name.clone(), c.title())),
    );
    targets
}

/// What the form of a relation recipe is given, and what its changes do to the draft.
#[component]
pub fn RelationForm(
    draft: Signal<Option<FieldDraft>>,
    schema: Schema,
    collection: String,
) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    let view = relations::view(&d.kind);
    let own_field =
        recipes::kind(&d.kind).is_some_and(|r| r.adds_field_to_owner() && !r.through_relations());
    let targets = target_choices(&schema, &d);
    let owner = schema
        .collections
        .iter()
        .find(|c| c.name == collection)
        .map_or_else(|| collection.clone(), |c| c.title());
    let info = RelationInfo {
        owner: collection.clone(),
        field: if own_field {
            d.name.clone()
        } else {
            d.rel_field.clone()
        },
        target: d.related.clone(),
        junction: d.junction.clone(),
        junction_default: junction_default(&schema, &collection, &d.related),
        alias: d.alias.clone(),
        required: d.required,
        on_delete: d.on_delete.clone(),
    };
    let form = view.define_form(&DefineCtx {
        owner,
        targets,
        draft: info.clone(),
        onchange: EventHandler::new(move |r: RelationInfo| {
            edit(draft, |x| {
                x.related = r.target;
                x.rel_field = r.field;
                x.junction = r.junction;
                x.alias = r.alias;
                x.required = r.required;
                x.on_delete = r.on_delete;
            })
        }),
        testid: "relation-target".into(),
    });
    rsx! {
        {form}
        div { "data-testid": "relation-sketch", {view.diagram(&info)} }
        p { class: "dimmed small rel-sentence", "data-testid": "relation-sentence", "{view.sentence(&info)}" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::{CollectionInfo, FieldInfo};
    use headla_wire::model::Index;

    fn junction(name: &str, ends: [&str; 2]) -> CollectionInfo {
        let field = |end: &str| FieldInfo {
            field: format!("{end}_id"),
            related: Some(end.into()),
            kind: "m2o".into(),
            ..Default::default()
        };
        CollectionInfo {
            name: name.into(),
            fields: ends.map(field).to_vec(),
            indexes: vec![Index {
                fields: ends.map(|e| format!("{e}_id")).to_vec(),
                unique: true,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    // Closest test: `a_junction_of_two_other_collections_keeps_its_key` (same module, builds a `Schema`); it is about junction keys, not targets.
    #[test]
    fn image_and_file_leave_the_target_no_other_choice_and_other_kinds_all_collections() {
        let schema = Schema {
            collections: vec![junction("a_b", ["a", "b"]), junction("c", ["a", "b"])],
            ..Default::default()
        };
        let mut d = FieldDraft::default();
        assert_eq!(
            target_choices(&schema, &d).len(),
            3,
            "choose + two collections"
        );
        d.picked = "c:image".into();
        let only = target_choices(&schema, &d);
        assert_eq!(only.len(), 1, "{only:?}");
        assert_eq!(only[0].0, "files");
    }

    #[test]
    fn a_junction_of_two_other_collections_keeps_its_key() {
        let schema = Schema {
            collections: vec![junction("a_b_c", ["a_b", "c"])],
            ..Default::default()
        };
        assert_eq!(junction_default(&schema, "posts", "tags"), "posts_tags");
        assert_eq!(junction_default(&schema, "a_b", "c"), "a_b_c");
        assert!(junction_default(&schema, "a", "b_c").starts_with("a_b_c_"));
        // An ID that names a collection and is no link makes no junction: the server refuses the key then, so it is the one shown.
        let mut plain = schema.clone();
        plain.collections[0].fields[1].kind = "uuid".into();
        assert_eq!(junction_default(&plain, "a", "b_c"), "a_b_c");
    }
}
