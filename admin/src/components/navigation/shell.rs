//! What the shell of the app lends to the components that move the person: go to a page, and open, close or toggle the right panel. The
//! app provides one [`Shell`] (`AppState::provide`); a link, a list or a page head asks for it. Without one (a unit test, a preview)
//! they do nothing, as a component with no [`Announcer`](crate::components::Announcer) says nothing.

use crate::router::Route;
use dioxus::prelude::*;

/// The moves a component may ask the shell for. Each field is an event the app answers.
#[derive(Clone, Copy)]
pub struct Shell {
    /// Go to a page (the app asks about unsaved changes first).
    pub navigate: Callback<Route>,
    /// Does the current page have a right panel at all?
    pub aside_available: Callback<(), bool>,
    /// Is the right panel open?
    pub aside_open: Callback<(), bool>,
    pub toggle_aside: Callback<()>,
    pub open_aside: Callback<()>,
    pub close_aside: Callback<()>,
}

/// The shell the app provided, if any.
pub fn use_shell() -> Option<Shell> {
    try_use_context::<Shell>()
}

#[cfg(test)]
#[path = "shell_tests.rs"]
mod tests;
