//! The state a field with a list shares (Select, MultiSelect, Autocomplete): open or closed, the
//! active option, the search text and the type-ahead buffer, and one function that turns a key
//! press into what happens (WAI-ARIA Authoring Practices "Select-Only Combobox" and "Combobox").

use super::keys::{self, Move};
use super::Opt;
use crate::platform::time::now_ms;
use dioxus::prelude::*;

/// How long typed letters count as one word of type-ahead.
const TYPED_MS: f64 = 700.0;

/// What a key press asks the field to do besides moving the active option.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Nothing for the field to do (the browser may).
    None,
    /// Choose this option (index into the options).
    Pick(usize),
    /// The list closed.
    Closed,
}

#[derive(Clone, Copy, PartialEq)]
pub struct ListState {
    pub open: Signal<bool>,
    /// The active option, as an index into the options.
    pub active: Signal<Option<usize>>,
    pub query: Signal<String>,
    typed: Signal<(String, f64)>,
}

pub fn use_list_state() -> ListState {
    ListState {
        open: use_signal(|| false),
        active: use_signal(|| None),
        query: use_signal(String::new),
        typed: use_signal(|| (String::new(), 0.0)),
    }
}

/// The options a search keeps, as indexes: the words are looked for in the label and the second line.
pub fn shown_of(options: &[Opt], query: &str) -> Vec<usize> {
    let texts: Vec<String> = options
        .iter()
        .map(|o| format!("{} {}", o.label, o.description))
        .collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    keys::filter(&texts, query)
}

/// Which of the shown options can be chosen.
fn enabled_of(options: &[Opt], shown: &[usize]) -> Vec<bool> {
    shown.iter().map(|&i| !options[i].disabled).collect()
}

impl ListState {
    /// Open the list with `at` active (the chosen option, else the first that can be chosen).
    pub fn open_at(mut self, options: &[Opt], shown: &[usize], at: Option<usize>) {
        self.typed.set((String::new(), 0.0));
        let first = shown.iter().copied().find(|&i| !options[i].disabled);
        self.query.set(String::new());
        self.active.set(at.filter(|i| shown.contains(i)).or(first));
        self.open.set(true);
    }

    pub fn close(mut self) {
        self.open.set(false);
        self.query.set(String::new());
    }

    /// Move the active option.
    pub fn go(mut self, options: &[Opt], shown: &[usize], m: Move) {
        let at = self
            .active
            .peek()
            .and_then(|a| shown.iter().position(|&i| i == a));
        let to = keys::step(at, &enabled_of(options, shown), m).map(|p| shown[p]);
        self.active.set(to);
    }

    /// Type-ahead with a printable character (words are kept for a moment).
    pub fn type_char(mut self, options: &[Opt], shown: &[usize], ch: &str) {
        let (word, at) = self.typed.peek().clone();
        let now = now_ms();
        let word = if now - at < TYPED_MS {
            word + ch
        } else {
            ch.to_string()
        };
        self.typed.set((word.clone(), now));
        let labels: Vec<&str> = shown.iter().map(|&i| options[i].label.as_str()).collect();
        let from = self
            .active
            .peek()
            .and_then(|a| shown.iter().position(|&i| i == a));
        if let Some(p) = keys::type_ahead(&labels, &enabled_of(options, shown), from, &word) {
            self.active.set(Some(shown[p]));
        }
    }

    /// A key pressed while the list is open. `editable` is true when a text field is being typed
    /// into (Home and End then belong to the text; Space types a space).
    pub fn key_open(
        self,
        e: &KeyboardEvent,
        options: &[Opt],
        shown: &[usize],
        editable: bool,
    ) -> Outcome {
        let key = e.key().to_string();
        let alt = e.modifiers().alt();
        if let Some(m) = keys::move_of(&key) {
            // In a text field Home and End move the cursor.
            if editable && matches!(m, Move::First | Move::Last) {
                return Outcome::None;
            }
            e.prevent_default();
            if alt && m == Move::Prev {
                return self.pick_active_quietly(options);
            }
            self.go(options, shown, m);
            return Outcome::None;
        }
        match key.as_str() {
            "Enter" => self.pick_active(e, options),
            " " if !editable => self.pick_active(e, options),
            "Tab" => self.pick_active_quietly(options),
            "Escape" => {
                e.prevent_default();
                e.stop_propagation();
                self.close();
                Outcome::Closed
            }
            k if !editable
                && k.chars().count() == 1
                && !e.modifiers().ctrl()
                && !e.modifiers().meta() =>
            {
                e.prevent_default();
                self.type_char(options, shown, k);
                Outcome::None
            }
            _ => Outcome::None,
        }
    }

    fn pick_active(self, e: &KeyboardEvent, options: &[Opt]) -> Outcome {
        e.prevent_default();
        self.pick_active_quietly(options)
    }

    fn pick_active_quietly(self, options: &[Opt]) -> Outcome {
        match self.active.peek().filter(|&i| !options[i].disabled) {
            Some(i) => Outcome::Pick(i),
            None => {
                self.close();
                Outcome::Closed
            }
        }
    }
}
