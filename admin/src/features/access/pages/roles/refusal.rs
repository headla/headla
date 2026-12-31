//! A refusal as the side panel of a cell shows it, and the step of the save that was refused.

use crate::i18n::{isolate, t};

/// The request of a save the server refused: the row policy comes first, then the grant that holds the presets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Policy,
    Grant,
}

/// A refusal as the panel shows it: its title (empty: the usual one), its text (empty: nothing was refused) and the step that said it
/// (none: the panel itself, or a step that is not a request of the save). Only a refusal of the grant can be about a "Fill in" row.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Refusal {
    pub title: String,
    pub text: String,
    pub step: Option<Step>,
}

impl From<String> for Refusal {
    fn from(text: String) -> Refusal {
        Refusal {
            text,
            ..Refusal::default()
        }
    }
}

impl Refusal {
    /// The words of the server for one step of the save.
    pub fn of(step: Step, text: String) -> Refusal {
        Refusal {
            step: Some(step),
            ..Refusal::from(text)
        }
    }

    /// The title and the text as one line, for a message outside the panel.
    pub fn line(self) -> String {
        if self.title.is_empty() {
            self.text
        } else {
            t!(
                "access-panel-refusal-line",
                title = self.title,
                text = isolate(&self.text)
            )
        }
    }
}
