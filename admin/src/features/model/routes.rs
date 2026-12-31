//! The routes of the `model` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::model::{CollectionModel, ModelPage};
use crate::i18n::{isolate, t};
use crate::router::{Need, PageKind, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// The data model: `/admin/model`.
    Index,
    /// One collection's model: `/admin/model/{c}`.
    Collection(String),
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Index => [Route::Index],
            Route::Collection(_) => [Route::Collection("articles".into())],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["model"] => Some(Route::Index),
            ["model", c] => Some(Route::Collection(c.to_string())),
            _ => None,
        }
    }

    fn path(&self) -> String {
        match self {
            Route::Index => "/model".into(),
            Route::Collection(c) => format!("/model/{c}"),
        }
    }

    fn title(&self) -> String {
        match self {
            Route::Index => t!("common-data-model"),
            Route::Collection(c) => t!(
                "model-routes-data-model",
                c = isolate(&crate::app::state::built_in_title(c))
            ),
        }
    }

    fn panel(&self, _: bool) -> Panel {
        match self {
            Route::Index => Panel::of("list"),
            Route::Collection(_) => Panel::of("collection"),
        }
    }

    /// The list of collections is read; one collection's editor edits one thing.
    fn kind(&self, _: bool) -> PageKind {
        match self {
            Route::Index => PageKind::List,
            Route::Collection(_) => PageKind::Form,
        }
    }

    fn section(&self) -> String {
        "model".into()
    }

    /// Reading the data model is enough to see it; its buttons ask for more (issue #544).
    fn needs(&self) -> Need {
        Need::on("headla:schema", "select")
    }

    fn render(&self) -> Element {
        match self {
            Route::Index => rsx! { ModelPage {} },
            Route::Collection(c) => rsx! { CollectionModel { key: "{c}", collection: c.clone() } },
        }
    }
}
