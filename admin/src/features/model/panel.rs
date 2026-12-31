//! The right panel on a data model page: this collection at a glance.

use crate::app::state::AppState;
use crate::components::lucide::CollectionIcon;
use crate::i18n::t;
use dioxus::prelude::*;

#[component]
pub fn CollectionAside(name: String) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone();
    let Some((info, items)) = schema.as_ref().and_then(|s| {
        s.collection(&name)
            .map(|c| (c.clone(), s.counts.get(&name).copied()))
    }) else {
        return rsx! {};
    };
    let kind = if info.is_single {
        t!("common-single-item")
    } else {
        t!("model-panel-collection")
    };
    // Titles, as the lists show them, not the keys of the database.
    let label = info
        .label_field()
        .map(|key| {
            info.fields
                .iter()
                .find(|f| f.field == key)
                .map_or_else(|| key.clone(), |f| f.title())
        })
        .unwrap_or_else(|| "—".into());
    let facts = [
        (t!("common-table"), info.title()),
        (t!("common-kind"), kind.to_string()),
        (
            t!("model-model-id-type"),
            super::id_types::name(&info.id_type),
        ),
        (t!("common-fields"), info.fields.len().to_string()),
        (
            t!("model-panel-items"),
            items.map(|n| n.to_string()).unwrap_or_else(|| "—".into()),
        ),
        (t!("model-panel-label-field"), label),
    ];
    rsx! {
        section { class: "aside-section", "data-testid": "aside-collection",
            h3 { class: "aside-heading",
                CollectionIcon { name: info.name.clone(), icon: info.icon.clone(), color: info.color.clone(), size: 16 }
                " {info.title()}"
            }
            dl { class: "kv aside-kv",
                for (label, value) in facts {
                    dt { key: "{label}-k", "{label}" }
                    dd { "{value}" }
                }
            }
        }
    }
}
