//! The `m2o` recipe (admin half): a many-to-one. The form asks for the collection the field points at; the diagram draws
//! `owner.field -> target.id`.

use crate::i18n::{isolate, t};
use crate::presentation::shared::relation::{many_to_one_sentence, LinkDiagram, target_select};
use crate::presentation::{DefineCtx, RelationGallery, RelationInfo, RelationView};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the many-to-one recipe.
    ManyToOne: "m2o", order 10
}

impl RelationView for ManyToOne {
    fn define_form(&self, c: &DefineCtx) -> Element {
        let description = t!("relations-m2o-each-item-of-points-at", owner = isolate(&c.owner));
        target_select(c, t!("common-points-to"), description)
    }

    fn sentence(&self, r: &RelationInfo) -> String {
        many_to_one_sentence(r)
    }

    fn diagram(&self, r: &RelationInfo) -> Element {
        rsx! { LinkDiagram { from: r.owner.clone(), field: r.field.clone(), to: r.target.clone(), sentence: many_to_one_sentence(r) } }
    }

    fn gallery(&self) -> RelationGallery {
        let info = RelationInfo {
            owner: "articles".into(),
            field: "author".into(),
            target: "authors".into(),
            ..RelationInfo::default()
        };
        RelationGallery::new(info, &["authors", "articles", "site_settings"])
    }
}
