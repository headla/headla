//! The routes of the `access` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::policies::PoliciesPage;
use super::pages::roles::RolesPage;
use crate::i18n::t;
use crate::router::{Need, PageKind, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// The list of roles (`/admin/roles`) or the page of one role (`/admin/roles/{role}`).
    Roles(Option<String>),
    /// The list of access policies (`/admin/policies`) or the page of one policy (`/admin/policies/{id}`).
    Policies(Option<String>),
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Roles(None) => [Route::Roles(None)],
            Route::Roles(Some(_)) => [Route::Roles(Some("editor".into()))],
            Route::Policies(None) => [Route::Policies(None)],
            Route::Policies(Some(_)) => [Route::Policies(Some("p1".into()))],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["roles"] => Some(Route::Roles(None)),
            ["roles", r] => Some(Route::Roles(Some(r.to_string()))),
            ["policies"] => Some(Route::Policies(None)),
            ["policies", p] => Some(Route::Policies(Some(p.to_string()))),
            _ => None,
        }
    }

    fn path(&self) -> String {
        match self {
            Route::Roles(None) => "/roles".into(),
            Route::Roles(Some(r)) => format!("/roles/{r}"),
            Route::Policies(None) => "/policies".into(),
            Route::Policies(Some(p)) => format!("/policies/{p}"),
        }
    }

    fn title(&self) -> String {
        match self {
            Route::Roles(_) => t!("access-routes-roles-permissions"),
            Route::Policies(_) => t!("access-policies-title"),
        }
    }

    /// The list has the details of the row; the page of a role has the facts of that role (issue #351: the role view).
    fn panel(&self, _: bool) -> Panel {
        match self {
            Route::Roles(None) => Panel::of("list"),
            Route::Roles(Some(_)) => Panel::of("role"),
            // A policy has no members and no facts to show beside its table.
            Route::Policies(_) => Panel::NOTHING,
        }
    }

    /// One role is a form; the list of roles is a list.
    fn kind(&self, _: bool) -> PageKind {
        match self {
            Route::Roles(Some(_)) | Route::Policies(Some(_)) => PageKind::Form,
            Route::Roles(None) | Route::Policies(None) => PageKind::List,
        }
    }

    fn section(&self) -> String {
        match self {
            Route::Roles(_) => "roles".into(),
            Route::Policies(_) => "policies".into(),
        }
    }

    /// A role is one page of the roles, as the list is.
    fn page(&self) -> String {
        self.section()
    }

    /// The roles and their privileges need the right to read them (issue #544). The policies are in the menu only for a person who may
    /// manage roles (issue #1328: change them).
    fn needs(&self) -> Need {
        match self {
            Route::Roles(_) => Need::on("headla:roles", "select"),
            Route::Policies(_) => Need::on("headla:roles", "update"),
        }
    }

    fn render(&self) -> Element {
        match self {
            Route::Roles(r) => rsx! { RolesPage { selected: r.clone() } },
            Route::Policies(p) => rsx! { PoliciesPage { selected: p.clone() } },
        }
    }
}
