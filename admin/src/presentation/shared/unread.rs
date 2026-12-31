//! A relation field whose choices could not be read (issue #1698), the same for every control and for a page that is only read: what the field
//! holds in words (never a key, which names nothing to a person), and why under it, with what to do.

use super::{labeled, list_of, Ctl};
use crate::app::state::FieldInfo;
use crate::components::icons;
use crate::i18n::{isolate, t};
use crate::util::ended;
use dioxus::prelude::*;

/// What the relation field `f` with the form text `text` holds: a linked item, how many items, or none.
pub fn held(f: &FieldInfo, text: &str) -> String {
    let count = match f.holds_many() {
        true => list_of(text).len(),
        false => usize::from(!text.trim().is_empty()),
    };
    match count {
        0 => t!("common-none"),
        n if f.holds_many() => t!("formats-related-items", count = n),
        _ => t!("controls-relation-linked-item"),
    }
}

/// The message under the field `testid`: the choices could not be loaded, `why`, and what to do.
pub fn refused_note(testid: &str, why: &str) -> Element {
    let id = format!("{testid}-choices-error");
    rsx! {
        p { id: "{id}", class: "field-error", role: "alert", "data-testid": "{id}", {t!("controls-choices-failed", message = isolate(&ended(why)))} }
    }
}

/// The field of `c` in the item form: its label, what it holds in the quiet box of a value that is only read, with a lock mark, and the message.
pub fn unread(c: &Ctl, why: &str) -> Element {
    let lock = t!("controls-choices-locked");
    let words = held(&c.f, &c.value);
    let id = &c.testid;
    let held_box = rsx! {
        div { class: "read-value",
            div { class: "read-value-text", role: "group", "aria-labelledby": "{id}-label", "aria-describedby": "{id}-choices-error", "data-testid": "{id}",
                div { class: "read-value-body", "{words}" }
                span { class: "read-lock", role: "img", "aria-label": "{lock}", title: "{lock}", {icons::icon("lock", 14)} }
            }
        }
    };
    rsx! {
        {labeled(c, held_box)}
        {refused_note(id, why)}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{drawn, press};
    use crate::presentation::controls::FieldControl;
    use crate::presentation::shared::Offered;
    use std::cell::RefCell;

    type Case = (&'static str, &'static str, &'static str);

    thread_local!(static CASE: RefCell<Case> = const { RefCell::new(("", "", "")) });

    /// The control of the case (its id, the kind of the field, the text of the form) when its choices could not be read.
    fn refused() -> Element {
        let (control, kind, value) = CASE.with_borrow(|c| *c);
        let mut f = FieldInfo::of_kinds("link", kind, &[]);
        f.control = control.into();
        rsx! { FieldControl { f, value, options: Offered::Failed("No answer".into()), onchange: |_| {} } }
    }

    // The closest test is `tag_picker::tests::a_saved_tag_can_be_removed_only_once_its_label_is_there`; it cannot be extended because it is
    // about one control and its labels, and this is what every control with a relation draws without choices (issue #1698).
    #[test]
    fn a_control_without_its_choices_says_what_it_holds_and_why_it_is_locked() {
        let said = "The choices could not be loaded. No answer. Reload the page to try again.";
        for (control, kind, value, words) in [
            ("relation", "m2o", "key-1", "Linked item"),
            ("relation", "m2o", "", "None"),
            ("linked-item", "o2o", "key-1", "Linked item"),
            ("linked-item", "o2o-inverse", "", "None"),
            ("list-picker", "o2m", "[\"key-1\"]", "1 item"),
            ("list-picker", "o2m", "", "None"),
            ("tag-picker", "m2m", "[\"key-1\",\"key-2\"]", "2 items"),
            ("tag-picker", "m2m", "[]", "None"),
        ] {
            CASE.set((control, kind, value));
            let field = drawn(refused);
            let at = format!("{control} on {value:?}: {:?}", field.texts);
            assert!(field.says(words) && field.says(said), "{at}");
            assert!(
                !field.texts.iter().any(|t| t.contains("key-") || t == "…"),
                "{at}"
            );
            assert!(!press(refused, 0), "nothing can be pressed: {at}");
        }
    }
}
