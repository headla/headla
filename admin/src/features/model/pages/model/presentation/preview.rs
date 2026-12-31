//! The live preview of the data model editor: the field as it would be edited (its control, with a
//! sample value you can change) and as it would be shown in a table (its format, with the same
//! sample), made from the draft of the field before it is saved.

use super::super::field_editor::FieldDraft;
use super::sample::{draft_info, form_text, sample_value, with_related_title};
use crate::app::state::{FieldInfo, Schema, RELATIONS};
use crate::i18n::t;
use crate::presentation::controls::FieldControl;
use crate::presentation::formats;
use crate::presentation::shared::Offered;
use dioxus::prelude::*;

/// The control and the format of the draft, side by side, on a sample value.
#[component]
pub fn Preview(draft: FieldDraft, schema: Schema) -> Element {
    let info = draft_info(&draft);
    // The control is labelled by where it is shown, beside "In a table", under the one "Preview" heading.
    let in_form = FieldInfo {
        label: t!("model-model-in-form"),
        help_text: String::new(),
        required: false,
        ..info.clone()
    };
    let value = sample_value(&info);
    // The sample the person edits; it starts again when the kind of field or its control changes.
    let key = format!("{}|{}|{}", info.kind, info.control, info.choices.join(","));
    let start = form_text(&info, &value);
    let mut typed = use_signal(|| (key.clone(), start.clone()));
    if typed().0 != key {
        typed.set((key.clone(), start.clone()));
    }
    // The table shows the sample item by its title, as a real row would (issue #249).
    let shown = formats::cell(
        &schema,
        &info,
        &with_related_title(&schema, &info, value.clone()),
    );
    let relation = sample_choices(&info);
    rsx! {
        div { class: "card preview", "data-testid": "field-preview",
            h3 { class: "card-title preview-title", {t!("common-preview")} }
            div { class: "grid-2 preview-grid",
                div { "data-testid": "preview-control",
                    FieldControl {
                        f: in_form, value: typed().1, options: relation, disabled: false,
                        onchange: move |v: String| typed.set((key.clone(), v)),
                    }
                }
                div { class: "field",
                    div { class: "label", {t!("model-model-in-table")} }
                    div { class: "preview-cell", "data-testid": "preview-format", {shown} }
                }
            }
        }
    }
}

/// The sample choices of a relation field, of every kind there is: a relation without any would look as if they were still on their way, and
/// its control would show "Loading" for ever (issue #1394). A field that points at one item can also hold none.
fn sample_choices(info: &FieldInfo) -> Offered {
    if !RELATIONS.contains(&info.kind.as_str()) {
        return Offered::default();
    }
    let sample = ("1".to_string(), t!("common-sample-item-1").to_string());
    Offered::Known(match info.holds_many() {
        true => vec![sample],
        false => vec![(String::new(), t!("common-none-option")), sample],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_relation_kind_has_sample_choices_so_none_never_looks_like_loading() {
        let ids = |kind: &str| -> Vec<String> {
            let choices = sample_choices(&FieldInfo::of_kinds("field", kind, &[]));
            choices.pairs().iter().map(|(id, _)| id.clone()).collect()
        };
        for kind in RELATIONS {
            let many = ["o2m", "m2m"].contains(&kind);
            let want: &[&str] = if many { &["1"] } else { &["", "1"] };
            assert_eq!(ids(kind), want, "{kind}");
        }
        assert!(ids("string").is_empty());
    }
}
