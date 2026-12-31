//! Admin routes: clean `/admin/...` paths, read from and written to the address bar.
//!
//! Each feature owns its routes: it has a `Route` type in `features/<domain>/routes.rs` that implements
//! [`Screen`] (the addresses it answers, the name of each page, its right panel, the page it draws).
//! [`Route`] of the app has one variant for each feature and asks the feature, so a new page edits one
//! feature, and a new feature adds one variant here and one line to the list of the navigation.

use crate::components::Loader;
pub use crate::components::PageKind;
use crate::features::{
    access, activity, auth, automations, files, gallery, items, jobs, model, not_found, search,
    settings, users,
};
use dioxus::prelude::*;
pub use headla_wire::access_abilities::Need;

/// Every admin page lives under this path; the server answers all of them with the app.
pub const BASE: &str = "/admin";

/// The right panel a page asks for: the id of one view of the registry of panel views (`app/shell/aside/panels`, one module per
/// view). A feature names its own view by id, so it adds a panel without an edit here; the empty id is [`Panel::NOTHING`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Panel(&'static str);

impl Panel {
    /// Nothing useful: the page has no panel and no button for it.
    pub const NOTHING: Panel = Panel("");

    /// The panel of the view with this id (`list`, `item`, `role`, ...).
    pub const fn of(id: &'static str) -> Panel {
        Panel(id)
    }

    /// The id of the view (empty for [`Panel::NOTHING`]).
    pub fn id(self) -> &'static str {
        self.0
    }
}

/// The routes of one feature. Every feature implements it for its own route type.
pub trait Screen: Sized + Clone + PartialEq {
    /// Read the segments of a browser path below `/admin` (`["content", "articles", "1"]`); None when the
    /// path is not one of this feature's.
    fn parse(parts: &[&str]) -> Option<Self>;

    /// The path of this page below `/admin` (`/content/articles/1`).
    fn path(&self) -> String;

    /// What the page is called in the title of the document, as the navigation calls it.
    fn title(&self) -> String;

    /// What this page's right panel shows. A single-item collection is an item page, not a list:
    /// `single` says so.
    fn panel(&self, single: bool) -> Panel;

    /// Which navbar entry is highlighted.
    fn section(&self) -> String;

    /// What kind of page this is (issue #495): a list page uses the whole width, a form page a readable column (and the item page a rail of
    /// details beside it). The page frame draws the width from it, so no page sets one of its own. Every page says its kind: there is no default.
    /// `single`: a single-item collection is an item page.
    fn kind(&self, single: bool) -> PageKind;

    /// Which page this is for the shell: every route is its own page, except that picking another role
    /// stays on the roles page (and keeps its selected row).
    fn page(&self) -> String {
        self.path()
    }

    /// What the person needs to use the page (issue #544): the shell draws the no-access screen in its place for anyone who lacks it,
    /// and the navigation leaves out a link to it. The server refuses the same calls on its own.
    fn needs(&self) -> Need;

    /// The page.
    fn render(&self) -> Element;

    /// One route of each kind this feature has, for the tests that go over every page (issue #423: every panel a page asks for
    /// is drawn by a view).
    #[cfg(test)]
    fn samples() -> Vec<Self>;
}

/// The samples of a feature's `Route` for [`Screen::samples`]: one arm for each kind of route, a pattern and at least one route
/// it matches. The patterns are also the arms of a `match`, which the compiler checks covers every kind: a new kind of route does not
/// compile until it has an arm here, and an arm has no way to leave out its samples. A kind whose panel depends on what it holds is
/// split by it (`Roles(None)` and `Roles(Some(_))`), so the match asks for both. A sample that does not match its own pattern fails
/// the tests that call it.
#[cfg(test)]
macro_rules! samples {
    ($ty:ident { $($pat:pat => [$($sample:expr),+ $(,)?]),+ $(,)? }) => {{
        fn every_kind_has_an_arm(r: &$ty) {
            match r {
                $($pat => {})+
            }
        }
        let mut all: Vec<$ty> = Vec::new();
        $($(
            let s: $ty = $sample;
            every_kind_has_an_arm(&s);
            assert!(matches!(&s, $pat), "{s:?} is a sample of {}", stringify!($pat));
            all.push(s);
        )+)+
        all
    }};
}
#[cfg(test)]
pub(crate) use samples;

/// Declares `Route`: the home page and one variant for each feature, with the methods that ask the feature.
macro_rules! routes {
    ($($variant:ident($feature:ident)),* $(,)?) => {
        /// A page of the admin.
        #[derive(Clone, PartialEq, Debug)]
        pub enum Route {
            /// The address `/admin`: the first collection opens.
            Home,
            $(#[allow(missing_docs)] $variant($feature::routes::Route),)*
        }

        impl Route {
            /// Read a browser path such as `/admin/content/articles/1`.
            pub fn parse(path: &str) -> Route {
                let path = path.strip_prefix(BASE).unwrap_or(path);
                let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
                $(if let Some(r) = <$feature::routes::Route as Screen>::parse(&parts) {
                    return Route::$variant(r);
                })*
                Route::Home
            }

            /// The browser path of this page.
            pub fn path(&self) -> String {
                let rest = match self {
                    Route::Home => String::new(),
                    $(Route::$variant(r) => r.path(),)*
                };
                format!("{BASE}{rest}")
            }

            /// What this page is called in the title of the document.
            pub fn title(&self) -> String {
                match self {
                    Route::Home => crate::i18n::t!("router-home"),
                    $(Route::$variant(r) => r.title(),)*
                }
            }

            /// What this page's right panel shows (`single`: a single-item collection is an item page).
            pub fn panel(&self, single: bool) -> Panel {
                match self {
                    Route::Home => Panel::NOTHING,
                    $(Route::$variant(r) => r.panel(single),)*
                }
            }

            /// What kind of page this is, which sets its width (see [`Screen::kind`]).
            pub fn kind(&self, single: bool) -> PageKind {
                match self {
                    Route::Home => PageKind::List,
                    $(Route::$variant(r) => r.kind(single),)*
                }
            }

            /// Which navbar entry is highlighted.
            pub fn section(&self) -> String {
                match self {
                    Route::Home => "home".into(),
                    $(Route::$variant(r) => r.section(),)*
                }
            }

            /// Which page this is for the shell (see [`Screen::page`]).
            pub fn page(&self) -> String {
                match self {
                    Route::Home => self.path(),
                    $(Route::$variant(r) => r.page(),)*
                }
            }

            /// What the person needs to use this page (see [`Screen::needs`]).
            pub fn needs(&self) -> Need {
                match self {
                    Route::Home => Need::Anyone,
                    $(Route::$variant(r) => r.needs(),)*
                }
            }

            /// One route of each kind of every feature, and the home page.
            #[cfg(test)]
            pub fn samples() -> Vec<Route> {
                let mut all = vec![Route::Home];
                $(all.extend(<$feature::routes::Route as Screen>::samples().into_iter().map(Route::$variant));)*
                all
            }

            /// The page.
            pub fn render(&self) -> Element {
                match self {
                    Route::Home => rsx! { Loader {} },
                    $(Route::$variant(r) => r.render(),)*
                }
            }
        }
    };
}

impl Route {
    /// The list of the items of the collection `name`: the media library for the files, which have pages of their own (issue #1378).
    pub fn list_of(name: &str) -> Route {
        if name == headla_core::files::COLLECTION {
            Route::Files(files::Route::Library)
        } else {
            Route::Items(items::Route::List(name.to_string()))
        }
    }

    /// The page of one item of the collection `name`: for a file, the media library with its details open.
    pub fn item_of(name: &str, id: headla_core::Key) -> Route {
        if name == headla_core::files::COLLECTION {
            Route::Files(files::Route::of(&id.to_string()))
        } else {
            Route::Items(items::Route::Edit(name.to_string(), id))
        }
    }
}

routes! {
    Items(items),
    Model(model),
    Users(users),
    Access(access),
    Activity(activity),
    Settings(settings),
    Auth(auth),
    Jobs(jobs),
    Automations(automations),
    Files(files),
    Gallery(gallery),
    Search(search),
    // Last: it answers every address that no feature above has (issue #262).
    NotFound(not_found),
}

/// The current page from the address bar.
pub fn current_path() -> String {
    crate::platform::location::path()
}

#[cfg(test)]
#[path = "router_needs_tests.rs"]
mod needs_tests;
#[cfg(test)]
#[path = "router_panel_tests.rs"]
mod panel_tests;
#[cfg(test)]
#[path = "router_tests.rs"]
mod tests;
