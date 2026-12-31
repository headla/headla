//! The layout of a field in the item form (issue #284): how much of a row it takes, the heading of the section it starts and whether that
//! section folds. Nothing is saved for a width until one is chosen, so a field keeps following its control.

use super::field_editor::{edit, FieldDraft};
use crate::components::{SelectField, Switch, TextField};
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::Width;

/// The widths as the editor words them; the empty word is the width the control needs.
fn options() -> Vec<(String, String)> {
    vec![
        (String::new(), t!("model-model-width-auto")),
        (Width::Full.api_name().into(), t!("model-model-width-full")),
        (Width::Half.api_name().into(), t!("model-model-width-half")),
    ]
}

/// The select of the width.
#[component]
pub fn WidthField(draft: Signal<Option<FieldDraft>>) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    let shown = d
        .width
        .map(|w| w.api_name())
        .unwrap_or_default()
        .to_string();
    rsx! {
        SelectField {
            label: t!("model-model-width"), value: shown, options: options(), testid: "field-width",
            description: t!("model-model-width-hint"),
            onchange: move |v: String| edit(draft, |x| x.width = Width::from_api(&v)),
        }
    }
}

/// The width, the heading and the fold switch of a field in the item form.
#[component]
pub fn LayoutField(draft: Signal<Option<FieldDraft>>) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    let has_heading = !d.section.trim().is_empty();
    rsx! {
        div { class: "grid-2",
            WidthField { draft }
            TextField {
                label: t!("model-model-section"), value: d.section.clone(), testid: "field-section", max_length: 80,
                placeholder: t!("model-model-section-example"), description: t!("model-model-section-hint"),
                oninput: move |v: String| edit(draft, |x| { x.section = v; if x.section.trim().is_empty() { x.collapsible = false } }),
            }
        }
        if has_heading {
            Switch { label: t!("model-model-section-folds"), checked: d.collapsible, testid: "field-section-folds",
                onchange: move |b| edit(draft, |x| x.collapsible = b) }
        }
    }
}
