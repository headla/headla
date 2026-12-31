//! The `o2m` recipe (admin half): a one-to-many. The form asks for the collection with many items and what to call the field
//! on it that points back; the diagram draws `many.field -> one.id`.

use crate::i18n::{isolate, t};
use crate::components::TextField;
use crate::presentation::shared::relation::{one_to_many_sentence, LinkDiagram, target_select};
use crate::presentation::{DefineCtx, RelationGallery, RelationInfo, RelationView};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the one-to-many recipe.
    OneToMany: "o2m", order 20
}

impl RelationView for OneToMany {
    fn define_form(&self, c: &DefineCtx) -> Element {
        let (draft, onchange) = (c.draft.clone(), c.onchange);
        let (for_field, for_alias) = (draft.clone(), draft.clone());
        let description = t!("relations-o2m-one-item-of-has-many", owner = isolate(&c.owner));
        rsx! {
            {target_select(c, t!("relations-o2m-collection-with-many-items"), description)}
            TextField {
                label: t!("relations-o2m-field-on-that-collection"),
                value: c.draft.field.clone(),
                required: true,
                placeholder: "author",
                description: t!("relations-o2m-field-of-many-side-that"),
                testid: "relation-field-o2m",
                oninput: move |field: String| onchange.call(RelationInfo { field, ..for_field.clone() }),
            }
            TextField {
                label: t!("common-show-on-this-collection-as"),
                value: c.draft.alias.clone(),
                placeholder: "comments",
                description: t!("relations-o2m-optional-field-of-this-collection"),
                testid: "relation-alias-o2m",
                oninput: move |alias: String| onchange.call(RelationInfo { alias, ..for_alias.clone() }),
            }
        }
    }

    fn sentence(&self, r: &RelationInfo) -> String {
        one_to_many_sentence(r)
    }

    fn diagram(&self, r: &RelationInfo) -> Element {
        rsx! { LinkDiagram { from: r.target.clone(), field: r.field.clone(), to: r.owner.clone(), sentence: one_to_many_sentence(r) } }
    }

    fn gallery(&self) -> RelationGallery {
        let info = RelationInfo {
            owner: "authors".into(),
            field: "author".into(),
            target: "articles".into(),
            ..RelationInfo::default()
        };
        RelationGallery::new(info, &["articles", "comments", "site_settings"])
    }
}
