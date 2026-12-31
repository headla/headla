//! The `m2m` recipe (admin half): a many-to-many. The form asks for the other collection and what to call the junction
//! collection that holds one row for each link; the diagram draws `a.id <- junction -> b.id`.

use crate::i18n::{isolate, t};
use crate::components::TextField;
use crate::presentation::shared::relation::{
    default_junction, many_to_many_sentence, JunctionDiagram, target_select,
};
use crate::presentation::{DefineCtx, RelationGallery, RelationInfo, RelationView};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the many-to-many recipe.
    ManyToMany: "m2m", order 30
}

impl RelationView for ManyToMany {
    fn define_form(&self, c: &DefineCtx) -> Element {
        let (draft, onchange) = (c.draft.clone(), c.onchange);
        let (for_junction, for_alias) = (draft.clone(), draft.clone());
        let placeholder = default_junction(&c.draft);
        let description = t!("relations-m2m-items-of-and-of-this", owner = isolate(&c.owner));
        rsx! {
            {target_select(c, t!("relations-m2m-link-with"), description)}
            TextField {
                label: t!("relations-m2m-junction-collection"),
                value: c.draft.junction.clone(),
                placeholder,
                description: t!("relations-m2m-holds-one-row-for-each"),
                testid: "relation-junction-m2m",
                oninput: move |junction: String| onchange.call(RelationInfo { junction, ..for_junction.clone() }),
            }
            TextField {
                label: t!("common-show-on-this-collection-as"),
                value: c.draft.alias.clone(),
                placeholder: "tags",
                description: t!("relations-m2m-optional-field-of-this-collection"),
                testid: "relation-alias-m2m",
                oninput: move |alias: String| onchange.call(RelationInfo { alias, ..for_alias.clone() }),
            }
        }
    }

    fn sentence(&self, r: &RelationInfo) -> String {
        many_to_many_sentence(r)
    }

    fn diagram(&self, r: &RelationInfo) -> Element {
        let junction = if r.junction.is_empty() {
            default_junction(r)
        } else {
            r.junction.clone()
        };
        rsx! { JunctionDiagram { left: r.owner.clone(), junction, right: r.target.clone(), sentence: many_to_many_sentence(r) } }
    }

    fn gallery(&self) -> RelationGallery {
        let info = RelationInfo {
            owner: "articles".into(),
            target: "tags".into(),
            ..RelationInfo::default()
        };
        RelationGallery::new(info, &["tags", "authors", "site_settings"])
    }
}
