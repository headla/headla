//! The `relation` control (admin half): an item of the related collection, found by typing (the shared select with its search
//! box); the items it lists are the ones the page loaded, up to the `limit` of the options.

use crate::i18n::t;
use crate::components::{Opt, Select};
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::{labeled_for, Ctl, Offered};
use crate::app::state::FieldInfo;
use dioxus::prelude::*;

/// An item of the related collection, found by typing.
#[component]
pub fn RelationControl(
    f: FieldInfo,
    value: String,
    onchange: EventHandler<String>,
    testid: String,
    disabled: bool,
    options: Offered,
) -> Element {
    // Until its choices come the field still holds its item.
    let options = match options {
        Offered::Known(pairs) => pairs,
        Offered::Loading | Offered::Failed(_) => vec![(value.clone(), value.clone())],
    };
    let mut opts: Vec<Opt> = options
        .iter()
        .filter(|(v, _)| !v.is_empty())
        .map(|(v, l)| Opt::new(v, l))
        .collect();
    opts.truncate(f.relation_limit().max(1) as usize);
    rsx! {
        Select {
            id: "{testid}-input", value, options: opts, onchange, testid: "{testid}", aria_label: "{f.field}",
            clearable: !f.required, disabled, placeholder: if f.required { t!("common-choose") } else { t!("controls-relation-none", label = f.title().to_lowercase()) },
        }
    }
}

headla_core::registry_entry! {
    /// The view of the `relation` control.
    Relation: "relation"
}

impl ControlView for Relation {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, options, disabled, testid, .. } = c.clone();
        // No icon before the label: no other label has one (issue #341).
        let inner = rsx! { RelationControl { f, value, onchange, testid, disabled, options } };
        labeled_for(c, inner, VNode::empty())
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("relation", "m2o", serde_json::json!({"id": 1})).items(&[("", &t!("common-none-option")), ("1", &t!("common-sample-item-1"))])
    }
}
