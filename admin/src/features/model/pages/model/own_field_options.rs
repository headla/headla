//! What a project may change of a field every file has (issue #1522). Uploads write these fields, so the server refuses every other option:
//! which ones may change is `OwnSetting` of `headla_core::model::own_options`, which the server asks too.

use super::field_basics::FieldLabel;
use super::field_editor::{edit, FieldDraft};
use super::layout_field::WidthField;
use super::place_field::PlaceField;
use super::presentation::PresentationEditor;
use crate::app::state::Schema;
use crate::components::TextField;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::model::own_options::OwnSetting;

/// The settings, under a line that says why there are no others.
#[component]
pub fn OwnFieldOptions(draft: Signal<Option<FieldDraft>>, schema: Schema) -> Element {
    rsx! {
        p { class: "description", style: "margin:0", "data-testid": "field-own-note", {t!("model-model-own-field-note")} }
        div { class: "grid-2",
            for setting in OwnSetting::ALL {
                div { key: "{setting:?}", class: if !half_row(setting) { "span-2" },
                    Setting { setting, draft, schema: schema.clone() }
                }
            }
        }
    }
}

/// The place and the width stand side by side; every other setting takes the whole row.
fn half_row(setting: OwnSetting) -> bool {
    matches!(setting, OwnSetting::Place | OwnSetting::Width)
}

/// The input of one setting.
#[component]
fn Setting(setting: OwnSetting, draft: Signal<Option<FieldDraft>>, schema: Schema) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    match setting {
        OwnSetting::Label => rsx! { FieldLabel { draft } },
        OwnSetting::Control => rsx! { PresentationEditor { draft, schema, control_only: true } },
        OwnSetting::Place => rsx! { PlaceField { draft } },
        OwnSetting::Width => rsx! { WidthField { draft } },
        OwnSetting::HelpText => rsx! {
            TextField { label: t!("model-model-help-text"), testid: "field-help-text", placeholder: t!("model-model-help-text-hint"), value: d.help_text.clone(),
                oninput: move |v| edit(draft, |x| x.help_text = v) }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `the_settings_a_project_may_change_are_the_words_and_the_look` (`own_options_tests.rs` in core); it cannot be
    // extended, because it holds which settings there are, and this holds how the dialog lays them out.
    #[test]
    fn the_place_and_the_width_share_a_row() {
        let half = OwnSetting::ALL.map(half_row);
        assert_eq!(half, [false, false, true, true, false]);
    }
}
