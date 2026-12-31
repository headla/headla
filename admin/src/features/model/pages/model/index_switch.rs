//! The "Index" switch of the field editor (issue #222): it asks for an index on the field, so lists that filter or sort by it get faster.
//! It is offered for a field that has a column of a type an index helps, and not where a constraint is an index already (a unique
//! field, a one-to-one) or where there is no column to index. A new many-to-one starts with it on: a list by the key is the common one.

use super::field_editor::FieldDraft;
use crate::components::Switch;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::FieldType;

/// Is an index offered for a field of this kind (its type word, as in the draft)?
pub fn offered(kind: &str, unique: bool) -> bool {
    !unique && kind != "o2o" && FieldType::from_api(kind).is_some_and(FieldType::indexable)
}

/// What the switch says about what the index is for.
pub fn hint(kind: &str) -> String {
    if kind == "m2o" {
        t!("model-model-makes-lists-of-items-by")
    } else {
        t!("model-model-makes-lists-that-filter-or")
    }
}

/// Whether a new field of this kind starts with an index: a many-to-one does.
pub fn starts_on(kind: &str) -> bool {
    kind == "m2o"
}

/// The switch, shown only where an index is offered.
#[component]
pub fn IndexSwitch(draft: Signal<Option<FieldDraft>>) -> Element {
    let mut draft = draft;
    let Some(d) = draft() else { return rsx! {} };
    if !offered(&d.kind, d.unique) {
        return rsx! {};
    }
    rsx! {
        div { class: "stack", style: "gap:2px", "data-testid": "field-index-option",
            Switch {
                label: t!("model-model-index"), checked: d.index, testid: "field-index",
                onchange: move |b| if let Some(x) = draft.write().as_mut() { x.index = b },
            }
            div { class: "description", "{hint(&d.kind)}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_index_is_offered_for_a_field_with_a_column_of_a_type_it_helps() {
        for kind in [
            "string", "integer", "float", "boolean", "dateTime", "uuid", "m2o",
        ] {
            assert!(offered(kind, false), "{kind}");
        }
    }

    #[test]
    fn it_is_not_offered_for_long_text_json_a_field_with_no_column_a_unique_field_or_a_one_to_one()
    {
        for kind in [
            "text",
            "json",
            "o2m",
            "m2m",
            "o2o",
            "o2o-inverse",
            "nonsense",
        ] {
            assert!(!offered(kind, false), "{kind}");
        }
        assert!(!offered("string", true), "its constraint is an index");
    }

    #[test]
    fn a_new_many_to_one_starts_with_an_index_and_nothing_else_does() {
        assert!(starts_on("m2o"));
        assert!(!starts_on("string") && !starts_on("integer"));
        assert!(hint("m2o").contains("relation") && hint("string").contains("filter or sort"));
    }
}
