//! The `o2o` recipe (admin half): a one-to-one. The form asks for the collection to link with, the field that holds the key,
//! what to call the field that shows the item on the other side, whether the link is required, and what happens to it when
//! the other item is deleted; the diagram draws `owner.field -> target.id`, unique.

use crate::i18n::{isolate, t};
use crate::components::{SelectField, Switch, TextField};
use crate::presentation::shared::relation::{one_to_one_sentence, LinkDiagram, target_select};
use crate::presentation::{DefineCtx, RelationGallery, RelationInfo, RelationView};
use dioxus::prelude::*;
use headla_core::model::relations;

headla_core::registry_entry! {
    /// The view of the one-to-one recipe.
    OneToOne: "o2o", order 40
}

/// The rules a one-to-one may choose from, as (value, label); the first is the default.
fn rules() -> Vec<(String, String)> {
    let kind = relations::kind("o2o");
    let list = kind.map_or(&[][..], |k| k.delete_rules());
    list.iter()
        .map(|r| (r.sql().to_string(), r.label().to_string()))
        .collect()
}

impl RelationView for OneToOne {
    fn define_form(&self, c: &DefineCtx) -> Element {
        let (draft, onchange) = (c.draft.clone(), c.onchange);
        let (for_field, for_alias, for_required, for_rule) = (draft.clone(), draft.clone(), draft.clone(), draft);
        let description = t!("relations-o2o-each-item-of-is-linked", owner = isolate(&c.owner));
        let on_delete = if c.draft.on_delete.is_empty() {
            "SET NULL".to_string()
        } else {
            c.draft.on_delete.clone()
        };
        rsx! {
            {target_select(c, t!("relations-o2o-linked-with"), description)}
            TextField {
                label: t!("relations-o2o-field-that-holds-link"),
                value: c.draft.field.clone(),
                required: true,
                placeholder: "member",
                description: t!("relations-o2o-field-of-this-collection-that"),
                testid: "relation-field-o2o",
                oninput: move |field: String| onchange.call(RelationInfo { field, ..for_field.clone() }),
            }
            TextField {
                label: t!("common-show-on-other-collection-as"),
                value: c.draft.alias.clone(),
                placeholder: "profile",
                description: t!("common-optional-field-of-other-collection"),
                testid: "relation-alias-o2o",
                oninput: move |alias: String| onchange.call(RelationInfo { alias, ..for_alias.clone() }),
            }
            SelectField {
                label: t!("relations-o2o-when-linked-item-is-deleted"),
                value: on_delete,
                options: rules(),
                testid: "relation-rule-o2o",
                onchange: move |on_delete: String| onchange.call(RelationInfo { on_delete, ..for_rule.clone() }),
            }
            Switch {
                label: t!("relations-o2o-required-every-item-has-link"),
                checked: c.draft.required,
                onchange: move |required: bool| onchange.call(RelationInfo { required, ..for_required.clone() }),
            }
        }
    }

    fn sentence(&self, r: &RelationInfo) -> String {
        one_to_one_sentence(r)
    }

    fn diagram(&self, r: &RelationInfo) -> Element {
        rsx! { LinkDiagram { from: r.owner.clone(), field: r.field.clone(), to: r.target.clone(), sentence: one_to_one_sentence(r) } }
    }

    fn gallery(&self) -> RelationGallery {
        let info = RelationInfo {
            owner: "profiles".into(),
            field: "member".into(),
            target: "members".into(),
            alias: "profile".into(),
            ..RelationInfo::default()
        };
        RelationGallery::new(info, &["members", "profiles", "site_settings"])
    }
}
