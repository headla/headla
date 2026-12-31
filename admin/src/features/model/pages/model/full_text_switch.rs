//! The "Search by words" switch of the field editor (issue #293): a long text is also found by its words, through an index, in the search
//! language of its collection, which the hint names (the language itself is chosen in the collection settings). It is offered only for a
//! type that may be found by its words (`FieldType::by_words`), and it starts off: the index costs space, so a collection has it only
//! where it is wanted. While the field is not searched, or is hidden, the switch is disabled and off, and the line under it says why (issue
//! #1008); the draft keeps the choice, so switching the search on again brings it back.

use super::field_editor::{edit, searchable_by_default, FieldDraft};
use super::search_language;
use crate::components::Switch;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::FieldType;

/// Is the switch offered for a field of this kind (its type word, as in the draft)?
pub fn offered(kind: &str) -> bool {
    FieldType::from_api(kind).is_some_and(FieldType::by_words)
}

/// Why the switch of this draft cannot be on, in words; None when it can. The server refuses the same (`headla_core::search::words`).
fn unavailable(d: &FieldDraft) -> Option<String> {
    if d.hidden {
        return Some(t!("model-model-full-text-hidden"));
    }
    let searched = d.searchable.unwrap_or_else(|| searchable_by_default(d));
    (!searched).then(|| t!("model-model-full-text-unsearched"))
}

/// Is the switch on, as it is shown and saved: chosen, for a field that may have it?
pub fn is_on(d: &FieldDraft) -> bool {
    d.full_text && offered(&d.kind) && unavailable(d).is_none()
}

/// What the hint under the switch says: that the words are found through an index, in `language` (the collection's, by its name).
pub fn hint(language: &str) -> String {
    t!(
        "model-model-full-text-hint",
        language = isolate(&search_language::name(language))
    )
}

/// The switch, shown only where it is offered; `language` is the search language of the collection.
#[component]
pub fn FullTextSwitch(draft: Signal<Option<FieldDraft>>, language: String) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    if !offered(&d.kind) {
        return rsx! {};
    }
    let off = unavailable(&d);
    let disabled = off.is_some();
    let note = off.unwrap_or_else(|| hint(&language));
    rsx! {
        div { class: "stack", style: "gap:2px", "data-testid": "field-full-text-option",
            Switch {
                label: t!("model-model-full-text"), checked: is_on(&d), testid: "field-full-text", disabled,
                onchange: move |b| edit(draft, |x| x.full_text = b),
            }
            div { class: "description", "data-testid": "field-full-text-hint", "{note}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_offered_for_a_long_text_only() {
        assert!(offered("text"));
        for kind in ["string", "json", "integer", "m2o", "o2m", "nonsense"] {
            assert!(!offered(kind), "{kind}");
        }
    }

    // Closest test: `it_is_offered_for_a_long_text_only` above, which asks by the type alone; this one asks by the switches of a draft.
    #[test]
    fn it_is_off_with_the_reason_while_the_field_is_hidden_or_not_searched() {
        let draft = |searchable: Option<bool>, hidden: bool| FieldDraft {
            kind: "text".into(),
            full_text: true,
            searchable,
            hidden,
            ..FieldDraft::default()
        };
        for searched in [draft(None, false), draft(Some(true), false)] {
            assert!(is_on(&searched) && unavailable(&searched).is_none());
        }
        let off = draft(Some(false), false);
        assert!(!is_on(&off));
        assert!(unavailable(&off).is_some_and(|n| n.contains("Include in search")));
        for hidden in [draft(None, true), draft(Some(true), true)] {
            assert!(!is_on(&hidden));
            assert!(unavailable(&hidden).is_some_and(|n| n.contains("hidden")));
        }
    }

    #[test]
    fn the_hint_names_the_language_of_the_collection_in_words() {
        let english = hint("english");
        assert!(
            english.contains("English") && !english.contains("english"),
            "{english}"
        );
        let any = hint("simple");
        assert!(any.contains("Any language (whole words)"), "{any}");
        assert!(!any.contains("model-") && !any.contains('“'), "{any}");
        assert!(hint("").contains("Any language"), "no language is simple");
    }
}
