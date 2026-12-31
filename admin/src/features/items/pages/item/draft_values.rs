//! The values that a draft holds (issue #1936), in the notice of the draft and beside the form that schedules its publish: nobody makes a value live
//! that they have not had before them. Each is written whole, from the value itself and not from the text a form would make of it: the format of the
//! field says how, and leaves nothing out (`formats::exact`). Many or long ones scroll in their own box.

use super::draft_links::LinkNames;
use super::values::to_text;
use crate::app::state::{AppState, CollectionInfo, FieldInfo, RELATIONS};
use crate::i18n::t;
use crate::presentation::shared::held;
use crate::presentation::{controls, formats};
use dioxus::prelude::*;
use headla_wire::versions::Draft;
use serde_json::Value;

/// The fields of the draft with their values; a field that the collection lacks is a text.
fn fields_with_values(draft: &Draft, info: &CollectionInfo) -> Vec<(FieldInfo, Value)> {
    let held = draft.data.as_object().into_iter().flatten();
    held.map(|(key, value)| {
        let known = info.fields.iter().find(|f| &f.field == key).cloned();
        let f = known.unwrap_or_else(|| FieldInfo {
            field: key.clone(),
            ..FieldInfo::default()
        });
        (f, value.clone())
    })
    .collect()
}

/// The values of `draft`, whose links are called as `names` says; nothing when the person is shown none of its fields.
#[component]
pub fn DraftValues(
    info: CollectionInfo,
    draft: Draft,
    #[props(!optional)] names: LinkNames,
    testid: &'static str,
) -> Element {
    let st = use_context::<AppState>();
    let values = fields_with_values(&draft, &info);
    if values.is_empty() {
        return rsx! {};
    }
    let schema = st.schema.read().clone().unwrap_or_default();
    let shown = |f: &FieldInfo, value: &Value| {
        // Nothing is a dash and an empty text says so, whatever the control or the format makes of them: a field that is emptied is a change too.
        if value.is_null() {
            return formats::exact(&schema, f, value);
        }
        if value == "" {
            return rsx! { span { class: "dimmed", {t!("items-draft-empty-text")} } };
        }
        let text = &to_text(f, value);
        // A choice reads as the form names it, also where the lists write the stored word.
        if f.choices.contains(text) {
            return rsx! { "{f.value_text(text)}" };
        }
        if RELATIONS.contains(&f.kind.as_str()) {
            return match names.as_ref().and_then(|all| all.get(&f.field)) {
                Some(name) => rsx! { span { "{name}" } },
                None => rsx! { "{held(f, text)}" },
            };
        }
        let drawn = controls::view(&f.control).exact(text);
        drawn.unwrap_or_else(|| formats::exact(&schema, f, value))
    };
    rsx! {
        div { class: "draft-values", role: "group", tabindex: "0", "aria-label": t!("items-draft-values"), "data-testid": testid,
            dl {
                for (f, value) in values.iter() {
                    dt { key: "{f.field}", "{f.title()}" }
                    dd { class: "read-value-body", {shown(f, value)} }
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "draft_values_tests.rs"]
mod tests;
