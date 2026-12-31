//! One field of the item form: the control of the field (`components/controls`) draws it. A field that differs from its saved text is
//! marked (issue #277): a bar beside it, and the word "Changed" for a screen reader.
//! The slug fields that follow this field are made from it as it changes (`follow`). A person who may only read the item gets the control
//! disabled (issue #545).

use super::follow;
use super::problems::Problems;
use super::read_value::{is_text, ReadOnlyValue};
use crate::app::state::FieldInfo;
use crate::i18n::t;
use crate::presentation::controls::{help_of, FieldControl};
use crate::presentation::shared::Offered;
use dioxus::prelude::*;
use std::collections::HashMap;

#[component]
pub fn FieldInput(
    f: FieldInfo,
    options: Offered,
    form: Signal<HashMap<String, String>>,
    /// The text differs from the saved text.
    #[props(default)]
    changed: bool,
    problems: Signal<Problems>,
    /// The slug fields that follow this field.
    #[props(default)]
    followers: Vec<String>,
    /// The person may read the item and not change it (issue #545): the control is disabled.
    #[props(default)]
    locked: bool,
) -> Element {
    let name = f.field.clone();
    let (testid, message_id) = ids(&f.field);
    use_invalid_mark(problems, f.field.clone());
    let message = problems.read().get(&f.field).cloned();
    let value = form.read().get(&f.field).cloned().unwrap_or_default();
    let disabled = f.readonly || locked;
    // Nothing can be typed on a page the person may only read, so no field is marked as needed (issue #545 review).
    let f = FieldInfo {
        required: f.required && !locked,
        ..f
    };
    let class = box_class(super::rows::grid_class(&f), changed);
    let (box_id, mark) = (format!("field-box-{}", f.field), changed.then_some("true"));
    rsx! {
        div { class: "{class}", "data-testid": "{box_id}", "data-changed": mark,
            // A word with a dot on the line of the label, at the end of the field's column: inside the column, as tall as the label, and it
            // says what it means (issue #546 review: a bare bar in the gap was outside the column and had no words).
            if changed { span { class: "field-changed-note", "data-testid": "{box_id}-changed", {t!("items-item-field-changed")} } }
            if is_text(&f, locked) {
                ReadOnlyValue { f: f.clone(), text: value, help: help_of(&f), options }
            } else {
                FieldControl {
                    f,
                    value,
                    options,
                    disabled,
                    onchange: move |v: String| put(form, problems, &name, &followers, v),
                }
            }
            if let Some(text) = message {
                p { id: "{message_id}", class: "field-error", role: "alert", "data-testid": "{testid}-error", "{text}" }
            }
        }
    }
}

/// The test id of the field's control and the id of its message.
fn ids(field: &str) -> (String, String) {
    (format!("field-{field}"), format!("field-{field}-error"))
}

/// The box of the field says it is invalid and points at the message, and stops saying so when the message goes.
fn use_invalid_mark(problems: Signal<Problems>, field: String) {
    let (testid, message_id) = ids(&field);
    use_effect(move || match problems.read().get(&field) {
        Some(_) => crate::platform::invalid::mark(&testid, &message_id),
        None => crate::platform::invalid::clear(&testid),
    });
}

/// The classes of the box of a field: its place in the grid (`rows::grid_class`) and changed.
fn box_class(place: &'static str, changed: bool) -> String {
    [(!place.is_empty(), place), (changed, "field-changed")]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Put the new text `v` of the field `name` into the form, with the slugs that follow it.
fn put(
    mut form: Signal<HashMap<String, String>>,
    mut problems: Signal<Problems>,
    name: &str,
    followers: &[String],
    v: String,
) {
    let old = form.peek().get(name).cloned().unwrap_or_default();
    {
        let mut now = form.write();
        // A slug that still follows this field is made from the new text before it is stored.
        for key in followers {
            let current = now.get(key).cloned().unwrap_or_default();
            if let Some(slug) = follow::next(&old, &v, &current) {
                now.insert(key.clone(), slug);
            }
        }
        now.insert(name.to_string(), v);
    }
    // A field that is being corrected is not wrong any more until it is saved again.
    if problems.peek().contains_key(name) {
        problems.write().remove(name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::state::AppState;
    use crate::components::drawn;
    use std::cell::RefCell;

    type Case = (&'static str, &'static str);

    thread_local!(static CASE: RefCell<Case> = const { RefCell::new(("", "")) });

    /// A relation field of a page the person may only read, whose choices could not be read.
    fn locked() -> Element {
        use_context_provider(AppState::for_test);
        let (kind, text) = CASE.with_borrow(|c| *c);
        let form = use_signal(|| HashMap::from([("link".to_string(), text.to_string())]));
        let problems = use_signal(Problems::new);
        let options = Offered::Failed("No answer.".into());
        rsx! { FieldInput { f: FieldInfo::of_kinds("link", kind, &[]), options, form, problems, locked: true } }
    }

    // The closest test is `read_value::tests::a_read_page_shows_the_label_of_a_linked_item`; it cannot be extended because it looks a label up in
    // choices that came, and this is what the field draws when they did not (issue #1698).
    #[test]
    fn a_locked_link_without_its_choices_says_so_and_never_shows_its_key() {
        for (kind, text, words) in [
            ("m2o", "key-1", "Linked item"),
            ("o2o", "key-1", "Linked item"),
            ("o2o-inverse", "key-1", "Linked item"),
            ("m2m", "[\"key-1\",\"key-2\"]", "2 items"),
            ("m2o", "", "None"),
        ] {
            CASE.set((kind, text));
            let field = drawn(locked);
            let at = format!("{kind} on {text:?}: {:?}", field.texts);
            let why = "The choices could not be loaded. No answer. Reload the page to try again.";
            assert!(field.says(words) && field.says(why), "{at}");
            assert!(!field.texts.iter().any(|t| t.contains("key-")), "{at}");
        }
    }
}
