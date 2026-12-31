//! The scripted interactions of a control (issue #270): what a person does with it in the item form, how it then shows the value and what
//! the API holds. The self-test step `control-check` (`crates/check/src/steps/presentation/control_check/`) walks the registry and puts
//! every control through the same hard cases (click and type, select-all and retype, change, clear, paste, invalid input, keyboard only,
//! drag, touch, save and reload, the unsaved-change guard, the feel and the size of its targets). Every control says how it is used here, in
//! its own module, so a new control gets every check by default; a check that does not apply is named in [`Script::skip`] with the
//! reason, and a unit test of the self-test holds each skip to a check that exists.

use crate::model::FieldType;
use crate::presentation::ControlSpec;

/// One thing a person does in the item form. In a selector, `{id}` stands for the test id of the field (`field-<key>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Click the element (a tap on a phone).
    Click(&'static str),
    /// Click the element of the selector whose words are the text (an option of a list, found by what it says, whatever its place).
    Pick(&'static str, &'static str),
    /// Type the text where the keyboard is.
    Type(&'static str),
    /// Press a key on what has the focus (`Enter`, `Space`, `ArrowDown`, `ArrowRight`, `Backspace`, `Escape`).
    Key(&'static str),
}

/// A value put in: what a person does, the text the control then shows (read from [`Script::shows`]; texts that depend on the
/// language of the browser are separated by `|`, any one of them will do) and what the API holds, as JSON text (a related row by its
/// name: `"one"`, `["one", "two"]`, a person by the name; a `*` in a string stands for any text, such as the day of a time; forms
/// separated by `|` for related rows, which come in no order of their own).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub acts: &'static [Act],
    pub shown: &'static str,
    pub stored: &'static str,
}

/// The field a control is tried on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setup {
    /// A field of this type; a control that picks from choices gets [`CHOICES`].
    Field(FieldType),
    /// A field of this type that holds the id of a person who can sign in, read by the person's name.
    Person(FieldType),
    /// A relation of this kind (`m2o`, `o2o`, `o2m`, `m2m`) to a collection that the check makes with two rows named `one` and `two`.
    Related(&'static str),
    /// A many-to-one relation to the media library, which the check fills with two pictures, `one.png` and `two.png`.
    Files,
}

/// The choices of a field whose control picks from choices.
pub const CHOICES: [&str; 3] = ["red", "green", "blue"];

/// How a control is used in the item form, for the self-test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Script {
    pub setup: Setup,
    /// The options of the control, as JSON text.
    pub options: &'static str,
    /// The element whose value (a box) or text (anything else) is what the control shows.
    pub shows: &'static str,
    /// The box that text is typed, pasted and selected in; empty for a control that has none.
    pub entry: &'static str,
    /// Put in with the mouse (and typed, after a click on the box).
    pub first: Sample,
    /// Put in over the first one (after select-all, in a box).
    pub second: Sample,
    /// Put in with the keyboard alone, from the moment Tab reaches the control.
    pub keys: Sample,
    /// What empties it (a box: select-all and Backspace when this is empty); then it shows "" and the API holds null.
    pub clear: &'static [Act],
    /// Texts that are not a value of the control, one of each kind (not a number, a number outside the limits): typed into the box, each
    /// has to stay there, marked, with a message.
    pub invalid: &'static [&'static str],
    /// The same for a further box of the control (the time beside a day): the box and the text.
    pub invalid_in: &'static [(&'static str, &'static str)],
    /// Is it a scale with a thumb to drag (it draws a `slider`)? The drag check and the drags of the touch and feel checks run on it.
    pub range: bool,
    /// The checks that do not apply: the id of each and why.
    pub skip: &'static [(&'static str, &'static str)],
}

/// The selector of the field's own element in the item form (the box of most controls).
pub const BOX: &str = "[data-testid={id}]";

impl Script {
    /// A control with one box that takes text: `first` and `second` are typed (what is typed, what the box shows, what is stored),
    /// [`Script::invalid`] adds the texts that are not a value (or `invalid` is in the skips). Typing the second one with the keyboard alone is the
    /// keyboard check.
    pub const fn typed(setup: Setup, entry: &'static str, first: Typed, second: Typed) -> Script {
        Script {
            setup,
            options: "{}",
            shows: entry,
            entry,
            first: first.sample(),
            second: second.sample(),
            keys: second.sample(),
            clear: &[],
            invalid: &[],
            invalid_in: &[],
            range: false,
            skip: &[],
        }
    }

    /// A control whose value is picked: the element that shows it, the samples (with the mouse, a second one over it, with the keyboard
    /// alone) and the acts that empty it; it leaves out the checks of [`PICKED`].
    pub const fn picked(
        setup: Setup,
        shows: &'static str,
        samples: [Sample; 3],
        clear: &'static [Act],
    ) -> Script {
        let [first, second, keys] = samples;
        Script {
            setup,
            options: "{}",
            shows,
            entry: "",
            first,
            second,
            keys,
            clear,
            invalid: &[],
            invalid_in: &[],
            range: false,
            skip: PICKED,
        }
    }

    /// The same script with texts that are not a value.
    pub const fn invalid(self, invalid: &'static [&'static str]) -> Script {
        Script { invalid, ..self }
    }

    /// The same script of a control that is a scale with a thumb to drag.
    pub const fn range(self) -> Script {
        Script {
            range: true,
            ..self
        }
    }

    /// The same script with these checks left out, each with its reason.
    pub const fn skip(self, skip: &'static [(&'static str, &'static str)]) -> Script {
        Script { skip, ..self }
    }

    /// The same script with these options.
    pub const fn options(self, options: &'static str) -> Script {
        Script { options, ..self }
    }

    /// The same script read from another element.
    pub const fn shows(self, shows: &'static str) -> Script {
        Script { shows, ..self }
    }

    /// Every text that is not a value, with the box it is typed into.
    pub fn wrong_texts(&self) -> Vec<(&'static str, &'static str)> {
        let own = self.invalid.iter().map(|text| (self.entry, *text));
        own.chain(self.invalid_in.iter().copied()).collect()
    }

    /// Why a check does not apply to the control, or None when it applies.
    pub fn skipped(&self, check: &str) -> Option<&'static str> {
        self.skip
            .iter()
            .find(|(id, _)| *id == check)
            .map(|(_, why)| *why)
    }

    /// The text that the first sample types (what the paste check pastes).
    pub fn typed_text(&self) -> String {
        self.first
            .acts
            .iter()
            .filter_map(|a| match a {
                Act::Type(t) => Some(*t),
                _ => None,
            })
            .collect()
    }
}

/// The checks a control whose value is picked (from choices, items or files) leaves out: it takes no typed text.
pub const PICKED: &[(&str, &str)] = &[
    ("retype", "nothing is typed: a value is picked"),
    ("paste", "nothing is typed: a value is picked"),
    ("invalid", "only the values offered can be picked"),
];

/// A value typed into a box: the text typed, the text the box then shows and the JSON the API holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Typed(pub &'static [Act], pub &'static str, pub &'static str);

impl Typed {
    const fn sample(self) -> Sample {
        Sample {
            acts: self.0,
            shown: self.1,
            stored: self.2,
        }
    }
}

/// How a control is used, for the self-test. Every control implements it in its own module; it is a trait of the rules
/// ([`crate::presentation::ControlRules`] requires it), so the web admin does not carry the scripts.
pub trait ControlScript: ControlSpec {
    fn script(&self) -> Script;
}

#[cfg(test)]
#[path = "script_tests.rs"]
mod tests;
