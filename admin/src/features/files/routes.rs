//! The routes of the `files` feature: the media library at `/admin/files`, and one file in it at `/admin/files/{id}`. The addresses of the
//! content pages of the collection (`/admin/content/files`) lead here too: a file is no item of the project's content (issue #1378).

use super::pages::library::LibraryPage;
use crate::i18n::t;
use crate::router::{Need, Panel, Screen};
use dioxus::prelude::*;

#[derive(Clone, PartialEq, Debug)]
pub enum Route {
    /// The media library: `/admin/files`.
    Library,
    /// The media library with the details of one file open: `/admin/files/{id}`.
    File(i64),
}

impl Route {
    /// The page of the file whose key is written `id`; the library when no file can have that key.
    pub fn of(id: &str) -> Route {
        id.parse().map_or(Route::Library, Route::File)
    }
}

impl Screen for Route {
    #[cfg(test)]
    fn samples() -> Vec<Route> {
        crate::router::samples!(Route {
            Route::Library => [Route::Library],
            Route::File(_) => [Route::File(1)],
        })
    }

    fn parse(parts: &[&str]) -> Option<Route> {
        match parts {
            ["files"] | ["content", "files"] => Some(Route::Library),
            ["files", id] | ["content", "files", id] => Some(Route::of(id)),
            _ => None,
        }
    }

    fn path(&self) -> String {
        match self {
            Route::Library => "/files".into(),
            Route::File(id) => format!("/files/{id}"),
        }
    }

    fn title(&self) -> String {
        t!("files-routes-files")
    }

    fn panel(&self, _: bool) -> Panel {
        Panel::NOTHING
    }

    fn section(&self) -> String {
        "files".into()
    }

    /// The media library needs the right to read the files (issue #544).
    fn needs(&self) -> Need {
        Need::on(headla_core::files::COLLECTION, "select")
    }

    fn render(&self) -> Element {
        let open = match self {
            Route::Library => None,
            Route::File(id) => Some(*id),
        };
        rsx! { LibraryPage { open } }
    }

    /// A list page: it uses the whole width (issue #495).
    fn kind(&self, _: bool) -> crate::components::PageKind {
        crate::components::PageKind::List
    }
}
