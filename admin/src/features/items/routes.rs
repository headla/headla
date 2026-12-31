//! The routes of the `items` feature: the addresses it answers, what each page is called, which right panel it
//! has, and the page it draws (`Screen`).

use super::pages::content::CollectionPage;
use super::pages::item::{page_key, ItemPage};
use super::pages::reserved::ReservedPage;
use crate::app::state::built_in_title;
use crate::app::state::CollectionInfo;
use crate::i18n::{isolate, t};
use crate::router::{Need, PageKind, Panel, Screen};
use dioxus::prelude::*;
use headla_core::model::system::must_be_renamed;
use headla_core::Key;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// A collection's list (or its one item): `/admin/content/{c}`.
    List(String),
    /// The form for a new item: `/admin/content/{c}/new`.
    New(String),
    /// An item: `/admin/content/{c}/{id}`; the key is a number or a UUID (issue #286).
    Edit(String, Key),
}

impl Route {
    /// The key of the collection the page is about.
    pub fn collection(&self) -> &str {
        match self {
            Route::List(c) | Route::New(c) | Route::Edit(c, _) => c,
        }
    }

    /// What the page is called when the collection is known: its own name, and its items by the names it gives them (issue #316).
    pub fn title_in(&self, info: &CollectionInfo) -> String {
        match self {
            Route::List(_) => info.title(),
            Route::New(_) => t!(
                "items-routes-new-in",
                noun = info.one(),
                collection = isolate(&info.title())
            ),
            Route::Edit(_, id) => t!(
                "items-routes-one-in",
                noun = info.one_start(),
                id = isolate(&id.to_string()),
                collection = isolate(&info.title())
            ),
        }
    }
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::List(_) => [Route::List("articles".into())],
            Route::New(_) => [Route::New("articles".into())],
            Route::Edit(..) => [Route::Edit("articles".into(), Key::Number(1))],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            // The files have pages of their own (`features/files/routes.rs`, issue #1378).
            ["content", c, ..] if *c == headla_core::files::COLLECTION => None,
            ["content", c] => Some(Route::List(c.to_string())),
            ["content", c, "new"] => Some(Route::New(c.to_string())),
            ["content", c, id] => Some(
                Key::read(id)
                    .map(|i| Route::Edit(c.to_string(), i))
                    .unwrap_or(Route::List(c.to_string())),
            ),
            _ => None,
        }
    }

    fn path(&self) -> String {
        match self {
            Route::List(c) => format!("/content/{c}"),
            Route::New(c) => format!("/content/{c}/new"),
            Route::Edit(c, id) => format!("/content/{c}/{id}"),
        }
    }

    fn title(&self) -> String {
        match self {
            Route::List(c) => built_in_title(c),
            Route::New(c) => t!(
                "items-routes-new-item-in",
                collection = isolate(&built_in_title(c))
            ),
            Route::Edit(c, id) => t!(
                "items-routes-item-in",
                id = isolate(&id.to_string()),
                collection = isolate(&built_in_title(c))
            ),
        }
    }

    fn panel(&self, single: bool) -> Panel {
        match self {
            Route::List(_) if single => Panel::of("item"),
            Route::List(_) => Panel::of("list"),
            Route::New(_) | Route::Edit(..) => Panel::of("item"),
        }
    }

    /// An item is a form with a rail of details; so is the one item of a single-item collection.
    fn kind(&self, single: bool) -> PageKind {
        match self {
            Route::List(_) if !single => PageKind::List,
            _ => PageKind::FormRail,
        }
    }

    fn section(&self) -> String {
        match self {
            Route::List(c) | Route::New(c) | Route::Edit(c, _) => format!("content:{c}"),
        }
    }

    /// A list and an item need to read the collection; a new item needs to add to it (issue #544).
    fn needs(&self) -> Need {
        match self {
            Route::List(c) | Route::Edit(c, _) => Need::on(c.as_str(), "select"),
            Route::New(c) => Need::on(c.as_str(), "insert"),
        }
    }

    fn render(&self) -> Element {
        if must_be_renamed(self.collection()) {
            return rsx! { ReservedPage { collection: self.collection().to_string() } };
        }
        match self {
            Route::List(c) => rsx! { CollectionPage { key: "{c}", collection: c.clone() } },
            // A new item saved with "Save and stay" keeps the page it was made on (`page_key`, issue #802).
            Route::New(c) => {
                rsx! { ItemPage { key: "{page_key(c, None)}", collection: c.clone(), id: None } }
            }
            Route::Edit(c, id) => {
                rsx! { ItemPage { key: "{page_key(c, Some(*id))}", collection: c.clone(), id: Some(*id) } }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Issue #995. The page titles of Headla's own `files` collection follow the language (the no-access page says them too); the closest
    // test is the route sample check of `router`, which does not set a language.
    #[test]
    fn the_pages_of_the_files_collection_are_titled_in_the_language_of_the_admin() {
        crate::i18n::set_language("ar");
        for route in [
            Route::List("files".into()),
            Route::New("files".into()),
            Route::Edit("files".into(), Key::Number(1)),
        ] {
            assert!(route.title().contains("الملفات"), "{}", route.title());
        }
        crate::i18n::set_language("en");
        assert_eq!(Route::List("files".into()).title(), "Files");
    }

    // The closest test is the one above; it cannot be extended because it is about the built-in name of one collection, and this is about the
    // names a project gives, with and without the collection known (issue #1324).
    #[test]
    fn the_names_in_a_page_title_are_set_apart_in_arabic() {
        let info = CollectionInfo {
            name: "articles".into(),
            label: "Articles".into(),
            singular: "Article".into(),
            ..CollectionInfo::default()
        };
        let new = Route::New("articles".into());
        let edit = Route::Edit("articles".into(), Key::Number(7));
        let tag = "ar";
        crate::i18n::set_language(tag);
        let news = [new.title_in(&info), new.title()];
        let edits = [edit.title_in(&info), edit.title()];
        crate::i18n::set_language("en");
        for title in news.iter().chain(&edits) {
            assert!(title.contains("\u{2068}Articles\u{2069}"), "{tag}: {title}");
        }
        for title in &edits {
            assert!(title.contains("\u{2068}7\u{2069}"), "{tag}: {title}");
        }
        assert_eq!(new.title_in(&info), "New article in Articles");
    }
}
