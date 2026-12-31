//! The routes of the `users` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::account::AccountPage;
use super::pages::users::{UserPage, UsersPage};
use crate::i18n::t;
use crate::router::{Need, PageKind, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// The people: `/admin/users`.
    List,
    /// A user: `/admin/users/{id}`.
    User(String),
    /// The form for a new user: `/admin/users/new`.
    New,
    /// Your account: password, two-factor sign-in, sessions: `/admin/account`.
    Account,
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::List => [Route::List],
            Route::User(_) => [Route::User("u1".into())],
            Route::New => [Route::New],
            Route::Account => [Route::Account],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["users"] => Some(Route::List),
            ["users", "new"] => Some(Route::New),
            ["users", id] => Some(Route::User(id.to_string())),
            ["account"] => Some(Route::Account),
            _ => None,
        }
    }

    fn path(&self) -> String {
        match self {
            Route::List => "/users".into(),
            Route::User(id) => format!("/users/{id}"),
            Route::New => "/users/new".into(),
            Route::Account => "/account".into(),
        }
    }

    fn title(&self) -> String {
        match self {
            Route::List => t!("common-users"),
            Route::User(_) => t!("users-routes-user"),
            Route::New => t!("common-new-user"),
            Route::Account => t!("users-routes-your-account"),
        }
    }

    fn panel(&self, _: bool) -> Panel {
        match self {
            Route::List => Panel::of("list"),
            Route::User(_) => Panel::of("user"),
            Route::New | Route::Account => Panel::NOTHING,
        }
    }

    /// A person, the form of a new person and your account are forms.
    fn kind(&self, _: bool) -> PageKind {
        match self {
            Route::List => PageKind::List,
            Route::User(_) | Route::New | Route::Account => PageKind::Form,
        }
    }

    fn section(&self) -> String {
        match self {
            Route::List | Route::User(_) | Route::New => "users".into(),
            Route::Account => "account".into(),
        }
    }

    /// The people need the right to read them, the form of a new person the right to add one; your own account is yours (issue #544).
    fn needs(&self) -> Need {
        match self {
            Route::List | Route::User(_) => Need::on("headla:users", "select"),
            Route::New => Need::on("headla:users", "insert"),
            Route::Account => Need::Anyone,
        }
    }

    fn render(&self) -> Element {
        match self {
            Route::List => rsx! { UsersPage {} },
            Route::User(id) => rsx! { UserPage { key: "{id}", id: Some(id.clone()) } },
            // Its own key, so going from the form to the saved user's page remounts.
            Route::New => {
                let new = "new";
                rsx! { UserPage { key: "{new}", id: None } }
            }
            Route::Account => rsx! { AccountPage {} },
        }
    }
}
