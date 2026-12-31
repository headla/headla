//! TypedInput: the box and the text field the date, time, number and colour inputs share. A
//! person types text; a `check` function says what it is (nothing, a valid value in its canonical
//! form, or not valid). A valid value is passed on at once, an empty field passes on an empty
//! value, and text that is not valid marks the field invalid and leaves the value alone (or, with `keep_wrong`, passes the text on so
//! that the form knows the field is wrong and does not save). Focusing the field selects all its text, so typing replaces it. Text that
//! is not a value is never repaired: it stays in the field after the person leaves it, the field is `aria-invalid`, and a message under it
//! (`expected`) names what is expected. While the field is not being edited it shows `shown`, the value the way people write it. The
//! children sit inside the box after the text field (a calendar button, steppers).

use crate::platform::dom;
use crate::util::box_class;
use dioxus::prelude::*;

/// What typed text is.
#[derive(Clone, PartialEq, Debug)]
pub enum Check {
    /// Nothing typed.
    Empty,
    /// A valid value, in the form the value is kept in.
    Valid(String),
    /// Text that is not a value.
    Invalid,
    /// A value that may not be used here (a number outside the limits), in the form the value is kept in. It is as wrong as `Invalid`,
    /// but what holds the value gets this form of it, never the text: "1.500" is 1500 to a German and 1.5 to a form.
    Outside(String),
}

impl Check {
    /// Does it mark the field invalid?
    fn is_wrong(&self) -> bool {
        matches!(self, Check::Invalid | Check::Outside(_))
    }

    /// The value the field passes on for the text `typed`: with `keep_wrong` a wrong one too, else the value stays as it is.
    fn held(self, typed: &str, keep_wrong: bool, value: &str) -> String {
        match self {
            Check::Empty => String::new(),
            Check::Valid(v) => v,
            Check::Outside(v) if keep_wrong => v,
            Check::Invalid if keep_wrong => typed.to_string(),
            Check::Invalid | Check::Outside(_) => value.to_string(),
        }
    }
}

/// What a TypedInput is given.
#[derive(Props, Clone, PartialEq)]
pub struct TypedProps {
    /// The value as people write it, shown while the field is not being edited.
    pub shown: String,
    pub check: Callback<String, Check>,
    /// Called with the canonical value (an empty text is an empty value).
    pub onchange: EventHandler<String>,
    /// The canonical value, for tests and assistive technology.
    #[props(default)]
    pub value: String,
    #[props(default)]
    pub id: String,
    /// The id of the box around the field (a popover is placed against it).
    #[props(default)]
    pub box_id: String,
    #[props(default)]
    pub class: String,
    /// The style of the box around the field (a number's box is as wide as its range).
    #[props(default)]
    pub style: String,
    #[props(default)]
    pub testid: String,
    #[props(default)]
    pub aria_label: String,
    #[props(default)]
    pub placeholder: String,
    /// A code or an address (a colour, a path): it stays left to right in a right-to-left language (issue #262).
    #[props(default)]
    pub ltr: bool,
    #[props(default = "text".to_string())]
    pub inputmode: String,
    /// `spinbutton` for a number; empty for none.
    #[props(default)]
    pub role: String,
    #[props(default)]
    pub disabled: bool,
    #[props(default)]
    pub readonly: bool,
    #[props(default)]
    pub invalid: bool,
    /// Called for every key press (arrow keys that change the value); it may prevent the default.
    #[props(default)]
    pub on_key: EventHandler<KeyboardEvent>,
    /// Extra `aria-valuenow`, `aria-valuemin` and `aria-valuemax` for a spinbutton.
    #[props(default)]
    pub range: (Option<String>, Option<String>, Option<String>),
    /// Only the text field, with no box around it (several fields in one box).
    #[props(default)]
    pub bare: bool,
    /// What is expected, said under the field when its text is not a value ("Use a time like 14:45"). Empty: nothing is said, and
    /// the text goes back to the value when the field is left.
    #[props(default)]
    pub expected: String,
    /// Pass text that is not a value on to `onchange` as it was typed, so that what holds the value is wrong too (and a form refuses
    /// to save it) instead of keeping the last good value without a word.
    #[props(default)]
    pub keep_wrong: bool,
    /// Cleans the text before it is looked at: the characters a box may not have never get in, pasted text included (a time box
    /// has no letters). The box is told when the text was changed. None: the text is as typed.
    #[props(default)]
    pub clean: Option<Callback<String, String>>,
    #[props(default)]
    pub children: Element,
}

/// Is the field showing text that is not a value?
fn is_wrong(typed: &Option<String>, check: &Callback<String, Check>) -> bool {
    typed
        .as_ref()
        .is_some_and(|t| check.call(t.clone()).is_wrong())
}

/// The text typed and the value the field held when it was typed or caused: while the value is still that one the typed text is what
/// the field shows; when something else changes the value (a calendar, a reset) the field shows the value again.
type Typed = Option<(String, String)>;

/// What typing does: remember the text, and pass on what it means.
fn on_input_for(
    typed: Signal<Typed>,
    check: Callback<String, Check>,
    (onchange, keep_wrong, value): (EventHandler<String>, bool, String),
    (clean, id): (Option<Callback<String, String>>, String),
) -> EventHandler<FormEvent> {
    let mut typed = typed;
    EventHandler::new(move |e: FormEvent| {
        let raw = e.value();
        let t = clean.map_or_else(|| raw.clone(), |c| c.call(raw.clone()));
        if t != raw && !id.is_empty() {
            dom::set_input_value(&id, &t);
        }
        let held = check.call(t.clone()).held(&t, keep_wrong, &value);
        typed.set(Some((t, held.clone())));
        if held != value {
            onchange.call(held);
        }
    })
}

/// What a key press does: keys that change the value replace what was typed, then the page's
/// own handler runs.
fn on_key_for(
    typed: Signal<Typed>,
    on_key: EventHandler<KeyboardEvent>,
) -> EventHandler<KeyboardEvent> {
    let mut typed = typed;
    EventHandler::new(move |e: KeyboardEvent| {
        if matches!(
            e.key(),
            Key::ArrowUp | Key::ArrowDown | Key::PageUp | Key::PageDown
        ) {
            typed.set(None);
        }
        on_key.call(e);
    })
}

#[component]
pub fn TypedInput(props: TypedProps) -> Element {
    let mut typed = use_signal(|| None::<(String, String)>);
    let (mut focused, mut fresh) = (use_signal(|| false), use_signal(|| false));
    // The typed text counts while the value is the one it made (or left alone).
    let live = typed()
        .filter(|(_, held)| *held == props.value)
        .map(|(t, _)| t);
    let wrong = is_wrong(&live, &props.check);
    let text = live.unwrap_or_else(|| props.shown.clone());
    let say = !props.expected.is_empty() && wrong && !focused();
    let hint = format!("{}-hint", props.id);
    let class = box_class(
        &format!("field-box {}", props.class),
        props.invalid || wrong,
        props.disabled,
        props.readonly,
    );
    let (now, low, high) = props.range.clone();
    let field = rsx! {
        input {
            id: "{props.id}", class: "field-input", r#type: "text", autocomplete: "off",
            dir: if props.ltr { Some("ltr") } else { None },
            role: if props.role.is_empty() { None } else { Some(props.role.clone()) },
            inputmode: "{props.inputmode}", placeholder: "{props.placeholder}",
            disabled: props.disabled, readonly: props.readonly,
            "aria-label": if props.aria_label.is_empty() { None } else { Some(props.aria_label.clone()) },
            "aria-invalid": if props.invalid || wrong { "true" } else { "false" },
            "aria-describedby": if say { Some(hint.clone()) } else { None },
            "aria-valuenow": now, "aria-valuemin": low, "aria-valuemax": high,
            "data-testid": "{props.testid}", "data-value": "{props.value}", value: "{text}",
            oninput: on_input_for(typed, props.check, (props.onchange, props.keep_wrong, props.value.clone()), (props.clean, props.id.clone())),
            onkeydown: on_key_for(typed, props.on_key),
            onfocus: {
                let id = props.id.clone();
                move |_| {
                    focused.set(true);
                    fresh.set(true);
                    if !id.is_empty() {
                        dom::select_text(&id);
                    }
                }
            },
            // The click that focused the field would put the caret where it fell and drop the selection: it does not.
            onmouseup: move |e| {
                if fresh() {
                    e.prevent_default();
                    fresh.set(false);
                }
            },
            onblur: {
                let (check, keep) = (props.check, !props.expected.is_empty());
                move |_| {
                    focused.set(false);
                    fresh.set(false);
                    // Text that is not a value stays, with its message, when the person leaves it; any other text becomes the value.
                    let wrong = typed.peek().as_ref().is_some_and(|(t, _)| check.call(t.clone()).is_wrong());
                    if !(keep && wrong) {
                        typed.set(None);
                    }
                }
            },
        }
    };
    if props.bare {
        return field;
    }
    rsx! {
        div { id: "{props.box_id}", class, style: "{props.style}",
            {field}
            {props.children}
        }
        if say {
            div { id: "{hint}", class: "error-text", role: "alert", "data-testid": "{props.testid}-error", "{props.expected}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_tells_a_valid_value_from_nothing_and_from_text_that_is_not_one() {
        assert_ne!(Check::Empty, Check::Invalid);
        assert_eq!(
            Check::Valid("2026-11-26".into()),
            Check::Valid("2026-11-26".into())
        );
        assert_ne!(Check::Valid("a".into()), Check::Valid("b".into()));
    }

    #[test]
    fn a_wrong_text_is_passed_on_only_when_it_is_kept_and_never_as_another_value() {
        let held = |check: Check, keep| check.held("1.500", keep, "7");
        assert_eq!(held(Check::Valid("1500".into()), false), "1500");
        assert_eq!(held(Check::Empty, false), "");
        assert_eq!(held(Check::Invalid, true), "1.500", "as it was typed");
        assert_eq!(held(Check::Outside("1500".into()), true), "1500");
        for wrong in [Check::Invalid, Check::Outside("1500".into())] {
            assert!(wrong.is_wrong());
            assert_eq!(held(wrong, false), "7", "the value stays as it is");
        }
        assert!(!Check::Empty.is_wrong() && !Check::Valid("7".into()).is_wrong());
    }
}
