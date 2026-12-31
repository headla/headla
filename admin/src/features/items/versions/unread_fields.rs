//! What the notice of a draft and the form that schedules its publish say when the publish changes more than the person is shown (issue #1884): the
//! server leaves out the fields they may not read, and says that there are some that their publish changes too.

use super::Change;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::versions::Draft;

/// What is said of `draft`, in which somebody else had `changed` something; None when the person is shown all of it, and when the words about the
/// change speak of the fields that are not shown already.
fn warning(draft: &Draft, changed: Option<Change>) -> Option<String> {
    if !draft.hidden || changed == Some(Change::Hidden) {
        return None;
    }
    let shown = draft.data.as_object().is_some_and(|data| !data.is_empty());
    Some(match shown {
        true => t!("items-draft-hidden-also"),
        false => t!("items-draft-hidden"),
    })
}

/// The warning beside `draft`, when there is one.
#[component]
pub fn UnreadFields(draft: Draft, changed: Option<Change>, testid: &'static str) -> Element {
    match warning(&draft, changed) {
        Some(said) => rsx! { p { class: "warn-note", "data-testid": testid, "{said}" } },
        None => rsx! {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Closest test: `a_change_of_a_field_that_is_not_shown_has_its_own_words` in `seen`, about those words; this is about what stands beside them.
    #[test]
    fn fields_that_are_not_shown_are_spoken_of_once_and_beside_those_that_are() {
        let draft = |data, hidden| Draft {
            data,
            hidden,
            ..Draft::default()
        };
        let alone = "Publishing it changes fields that are not shown to you.";
        let also = "Publishing it also changes fields that are not shown to you.";
        let said = |d: &Draft, changed| warning(d, changed).unwrap_or_default();
        let both = draft(json!({"bio": "Cook"}), true);
        assert_eq!(said(&draft(json!({}), true), None), alone);
        assert_eq!(said(&both, None), also);
        assert_eq!(said(&both, Some(Change::Shown)), also);
        assert_eq!(said(&both, Some(Change::Hidden)), "", "said by the change");
        assert_eq!(said(&draft(json!({"bio": "Cook"}), false), None), "");
    }
}
