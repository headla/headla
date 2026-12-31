//! What a search box of the global search asks: the text typed, and the hits of the last text the typing paused at (one request for a burst
//! of keys, and the answer to an earlier text never replaces a later one).

use super::super::api;
use crate::app::state::AppState;
use dioxus::prelude::*;
use headla_wire::search::Group;

/// How long typing pauses before the search is asked (milliseconds).
const PAUSE: u32 = 200;

/// The answer shown: the text it is for, its groups, or why the search failed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    pub text: String,
    pub groups: Vec<Group>,
    pub error: Option<String>,
}

/// A search box's state: the text in the box, the answer shown and the turn of the last key.
#[derive(Clone, Copy, PartialEq)]
pub struct Asked {
    pub typed: Signal<String>,
    pub found: Signal<Found>,
    turn: Signal<u32>,
    limit: usize,
    st: AppState,
}

impl Asked {
    /// The box now holds `text`: ask once the typing pauses.
    pub fn type_text(mut self, text: String) {
        self.typed.set(text.clone());
        let turn = *self.turn.peek() + 1;
        self.turn.set(turn);
        let (st, limit, turns, mut found) = (self.st, self.limit, self.turn, self.found);
        spawn(async move {
            gloo_timers::future::TimeoutFuture::new(PAUSE).await;
            if *turns.peek() != turn {
                return;
            }
            let answer = api::everywhere(st, &text, limit).await;
            if *turns.peek() == turn {
                found.set(match answer {
                    Ok(groups) => Found {
                        text,
                        groups,
                        error: None,
                    },
                    Err(e) => Found {
                        text,
                        groups: Vec::new(),
                        error: Some(e),
                    },
                });
            }
        });
    }
}

/// The state of a search box that asks at most `limit` hits of each collection, starting with `start` in the box (asked at once).
pub fn use_asked(limit: usize, start: String) -> Asked {
    let asked = Asked {
        typed: use_signal(|| start.clone()),
        found: use_signal(Found::default),
        turn: use_signal(|| 0),
        limit,
        st: use_context::<AppState>(),
    };
    use_hook(move || {
        if !start.trim().is_empty() {
            asked.type_text(start);
        }
    });
    asked
}
