//! The right panel of a person's page (`user`): the person's account, as the list shows it.

use super::list::SelectedRow;
use super::PanelView;
use crate::app::state::AppState;
use crate::features::users::{self, UserAside};
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::Entry;

/// The panel of a person's page.
pub struct User;

/// The view of the person panel (`user`).
pub static ENTRY: User = User;

impl Entry for User {
    fn id(&self) -> &'static str {
        "user"
    }
}

impl PanelView for User {
    fn render(&self, route: Route) -> Element {
        match route {
            Route::Users(users::Route::User(id)) => rsx! { PersonPanel { key: "{id}", id } },
            _ => rsx! {},
        }
    }
}

/// The person's account, or, once a row of their Activity tab is clicked, that entry (issue #512: the panel used to ignore the click).
#[component]
fn PersonPanel(id: String) -> Element {
    let st = use_context::<AppState>();
    if st.active.read().is_some() {
        return rsx! { SelectedRow {} };
    }
    rsx! { UserAside { id } }
}
