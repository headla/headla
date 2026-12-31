//! PinInput: a one-time code in separate boxes (six by default). Typing a character moves to the
//! next box; Backspace in an empty box goes back and clears the one before; the arrow keys, Home
//! and End move between boxes; a whole code can be pasted into any box, or put in the first by the
//! browser's autofill (`autocomplete="one-time-code"`), and fills every box. The group has a name
//! and each box says which digit it is. `oncomplete` is called when the last box is filled.

mod code;
mod field;
mod paste;

pub use field::CodeField;

use crate::components::focus;
use crate::i18n::{isolate, t};
use crate::util::unique_id;
use dioxus::prelude::*;

/// The characters a box edit adds: a box that already holds a character and gets a second one
/// takes the new one; more than one character at once (autofill) is a whole code.
fn typed_in(raw: &str, held: &str, len: usize, numeric: bool) -> Vec<char> {
    let all = code::clean(raw, len, numeric);
    match (all.len(), held.chars().next()) {
        (2, Some(h)) if all[0] == h => vec![all[1]],
        (2, Some(_)) => vec![all[0]],
        _ => all,
    }
}

/// What a PinInput is given.
#[derive(Props, Clone, PartialEq)]
pub struct PinProps {
    pub value: String,
    pub onchange: EventHandler<String>,
    #[props(default = 6)]
    pub length: usize,
    /// Digits only (the default), or letters and digits.
    #[props(default = true)]
    pub numeric: bool,
    #[props(default)]
    pub oncomplete: EventHandler<String>,
    #[props(default)]
    pub id: String,
    #[props(default)]
    pub testid: String,
    #[props(default = t!("components-pin-input-one-time-code").to_string())]
    pub aria_label: String,
    #[props(default)]
    pub disabled: bool,
    #[props(default)]
    pub invalid: bool,
}

/// Write characters into the code from a box on: tell the page, move the focus on, and say when
/// the code is complete.
fn applier(p: &PinProps, id: String) -> EventHandler<(String, usize, Vec<char>)> {
    let (length, onchange, oncomplete) = (p.length, p.onchange, p.oncomplete);
    EventHandler::new(move |(current, at, typed): (String, usize, Vec<char>)| {
        let (next, to) = code::put(&current, at, &typed, length);
        onchange.call(next.clone());
        if to < length {
            focus(&format!("{id}-{to}"));
        } else if next.chars().count() == length && !next.contains(' ') {
            oncomplete.call(next);
        }
    })
}

/// What a key does in box `i`: Backspace goes back, arrows and Home and End move.
fn on_key_for(p: &PinProps, id: String, i: usize) -> EventHandler<KeyboardEvent> {
    let (value, length, onchange) = (p.value.clone(), p.length, p.onchange);
    EventHandler::new(move |e: KeyboardEvent| {
        let go = |to: usize| focus(&format!("{id}-{to}"));
        match e.key() {
            Key::Backspace if code::at(&value, i).is_empty() && i > 0 => {
                e.prevent_default();
                onchange.call(code::put(&value, i - 1, &[], length).0);
                go(i - 1);
            }
            Key::ArrowLeft if i > 0 => {
                e.prevent_default();
                go(i - 1);
            }
            Key::ArrowRight if i + 1 < length => {
                e.prevent_default();
                go(i + 1);
            }
            Key::Home => {
                e.prevent_default();
                go(0);
            }
            Key::End => {
                e.prevent_default();
                go(length - 1);
            }
            _ => {}
        }
    })
}

/// One box of the code.
#[derive(Props, Clone, PartialEq)]
struct BoxProps {
    pin: PinProps,
    id: String,
    index: usize,
    apply: EventHandler<(String, usize, Vec<char>)>,
}

#[component]
fn PinBox(cell: BoxProps) -> Element {
    let BoxProps {
        pin,
        id,
        index: i,
        apply,
    } = cell;
    let held = code::at(&pin.value, i);
    let (length, numeric, current) = (pin.length, pin.numeric, pin.value.clone());
    let on_key = on_key_for(&pin, id.clone(), i);
    rsx! {
        input {
            id: "{id}-{i}", class: "pin-box", r#type: "text", inputmode: if numeric { "numeric" } else { "text" },
            autocomplete: if i == 0 { "one-time-code" } else { "off" }, disabled: pin.disabled,
            // A blank hint, so the style sheet can draw the mark of an empty box (issue #403); a screen reader reads nothing in it.
            placeholder: " ",
            "aria-label": t!("components-pin-input-character-of", aria_label = isolate(&pin.aria_label), i = i + 1, length = length),
            "aria-invalid": if pin.invalid { "true" } else { "false" },
            "data-testid": "{pin.testid}-{i}", value: "{held}",
            oninput: {
                let held = held.clone();
                move |e: FormEvent| apply.call((current.clone(), i, typed_in(&e.value(), &held, length, numeric)))
            },
            onkeydown: on_key,
        }
    }
}

#[component]
pub fn PinInput(props: PinProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("pin")
        } else {
            given
        }
    });
    let mut pasted = paste::use_paste(id.clone());
    let apply = applier(&props, id.clone());
    let (current, length, numeric) = (props.value.clone(), props.length, props.numeric);
    // Runs again when the code changes, so the paste is applied to the code as it is now.
    use_effect(use_reactive!(|(current,)| {
        let got = pasted();
        if let Some((text, at)) = got {
            pasted.set(None);
            let digits = code::clean(&text, length, numeric);
            if !digits.is_empty() {
                apply.call((current.clone(), at, digits));
            }
        }
    }));
    rsx! {
        div { id: "{id}", class: if props.invalid { "pin invalid" } else { "pin" }, role: "group", "aria-label": "{props.aria_label}",
            "data-testid": "{props.testid}", "data-value": "{props.value}",
            for i in 0..props.length {
                PinBox { key: "{i}", cell: BoxProps { pin: props.clone(), id: id.clone(), index: i, apply } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_character_in_a_full_box_replaces_the_first() {
        assert_eq!(typed_in("15", "1", 6, true), vec!['5']);
        assert_eq!(typed_in("51", "1", 6, true), vec!['5']);
        assert_eq!(typed_in("7", "", 6, true), vec!['7']);
    }

    #[test]
    fn an_autofilled_code_is_taken_whole() {
        assert_eq!(
            typed_in("123456", "", 6, true),
            "123456".chars().collect::<Vec<_>>()
        );
        assert_eq!(
            typed_in("123 456", "", 6, true),
            "123456".chars().collect::<Vec<_>>()
        );
        assert_eq!(typed_in("x", "", 6, true), Vec::<char>::new());
    }
}
