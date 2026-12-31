//! The choice of where the item form puts a field (issue #495): the writing column or the details rail. It shows the place of the field's
//! control until one is chosen, and only a choice is saved, so a field keeps following its control when nobody chose.

use super::field_editor::{edit, FieldDraft};
use super::presentation::sample::draft_place;
use crate::components::SelectField;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::Place;

/// The two places as the editor words them.
fn options() -> Vec<(String, String)> {
    vec![
        (Place::Main.api_name().into(), t!("model-model-place-main")),
        (
            Place::Details.api_name().into(),
            t!("model-model-place-details"),
        ),
    ]
}

/// The place to store for the person's pick: none when it is the place the control already gives, so the field keeps following its control.
fn chosen(d: &FieldDraft, picked: &str) -> Option<Place> {
    Place::from_api(picked).filter(|p| *p != draft_place(d))
}

/// The select of the place of the field in the item form.
#[component]
pub fn PlaceField(draft: Signal<Option<FieldDraft>>) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    let shown = d.place.unwrap_or_else(|| draft_place(&d));
    rsx! {
        SelectField {
            label: t!("model-model-place"), value: shown.api_name().to_string(), options: options(), testid: "field-place",
            description: t!("model-model-place-hint"),
            onchange: move |v: String| edit(draft, |x| x.place = chosen(x, &v)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test is `the_place_of_a_field_is_sent_only_when_it_is_not_the_one_of_its_control` (actions_tests); it cannot be
    // extended, because it builds the body of a save, and this decides what a pick stores in the draft.
    #[test]
    fn picking_the_place_of_the_control_stores_no_choice() {
        let dropdown = FieldDraft {
            kind: "string".into(),
            control: "dropdown".into(),
            ..FieldDraft::default()
        };
        assert_eq!(chosen(&dropdown, "details"), None);
        assert_eq!(chosen(&dropdown, "main"), Some(Place::Main));
        assert_eq!(chosen(&dropdown, "nonsense"), None);
    }
}
