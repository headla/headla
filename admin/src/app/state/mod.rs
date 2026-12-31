//! App-wide state shared through Dioxus context: session, current page, schema, notifications.

mod abilities;
mod appearance;
mod auth;
mod choices;
mod field_info;
mod field_rights;
mod junction;
mod kept_codes;
#[cfg(test)]
mod kept_codes_tests;
mod language;
pub mod layout;
mod leaving;
mod names;
pub use names::built_in_title;
pub mod prefs;
mod readable;
mod reads;
mod relation_options;
#[cfg(test)]
mod restore_tests;
mod rights;
mod schema;
#[cfg(test)]
mod session_tests;
mod toasts;
mod writes;
mod zone;

pub use crate::components::{data_table::ActiveRow, Toast};
pub use abilities::{AbilitiesRead, Gate};
pub use auth::{home_target, start_page, Session};
pub use choices::{oneshot, Receiver};
pub use field_info::{core_field, link_key};
pub use reads::Reads;
pub use rights::Rights;
pub use schema::{CollectionInfo, FieldInfo, Schema, RELATIONS};
pub use writes::Writes;
pub use zone::{project_zone, ZoneSource};
pub use {field_rights::FieldRights, layout::ShellLayout};

use crate::components::lucide::{IconSet, LoadedIcons};
use crate::components::{data_table::TableHost, Announcer, Shell};
use crate::features::items;
use crate::router::{current_path, Panel, Route};
use dioxus::prelude::*;
use headla_wire::users::Me;

#[derive(Clone, Copy, PartialEq)]
pub struct AppState {
    pub session: Signal<Option<Session>>,
    pub me: Signal<Option<Me>>,
    /// What the signed-in person may do (issue #544); none until it is read.
    pub abilities: Signal<Option<AbilitiesRead>>,
    /// The order of the reads of `abilities`: an answer older than the last one applied is dropped.
    abilities_order: Signal<abilities::ReadOrder>,
    /// The language the admin is written in (a tag of `i18n::languages`).
    pub language: Signal<String>,
    pub route: Signal<Route>,
    pub schema: Signal<Option<Schema>>,
    pub project: Signal<String>,
    /// A demo project (`--demo`): the header says so.
    pub demo: Signal<bool>,
    pub toasts: Signal<Vec<Toast>>,
    /// Bumped after writes so pages reload their data.
    pub version: Signal<u64>,
    /// Bumped when the item on the page changed behind its form (a version put back, a draft published): the form loads it again.
    pub item_reload: Signal<u64>,
    /// What the item page has shown the person of the draft of its item; None on any other page (issue #1853).
    pub seen_draft: Signal<Option<items::versions::Seen>>,
    pub ready_flag: Signal<bool>,
    next_toast: Signal<u64>,
    /// "Keep me signed in": the cookie outlasts the browser, and the session gets the long
    /// absolute timeout.
    pub remember: Signal<bool>,
    /// Sidebar collapsed? Right panel open? (remembered per user)
    pub shell: Signal<ShellLayout>,
    /// The slide-in menu on phones.
    pub nav_open: Signal<bool>,
    /// The row a list has selected, for the right panel.
    pub active: Signal<Option<ActiveRow>>,
    /// The Lucide icon set, once loaded.
    pub lucide: Signal<Option<IconSet>>,
    /// The page holds changes that are not saved: leaving it asks first (`leaving`).
    pub unsaved: Signal<bool>,
    /// Where the person tried to go while `unsaved`: the question "Discard your changes?" is asked while this is set.
    pub leaving: Signal<Option<Route>>,
    /// Recovery codes the sign-in page shows after a sign-out that took them from their own page (`kept_codes`).
    kept_codes: Signal<Vec<String>>,
    /// "Require it" was pressed (#1513) and the person sets up their own two-factor sign-in: the requirement for administrators follows.
    pub two_factor_offer: Signal<bool>,
}

impl AppState {
    fn blank(route: Route, language: String) -> AppState {
        AppState {
            session: Signal::new(None),
            me: Signal::new(None),
            abilities: Signal::new(None),
            abilities_order: Signal::new(abilities::ReadOrder::default()),
            language: Signal::new(language),
            route: Signal::new(route),
            schema: Signal::new(None),
            project: Signal::new(String::new()),
            demo: Signal::new(false),
            toasts: Signal::new(vec![]),
            version: Signal::new(0),
            item_reload: Signal::new(0),
            seen_draft: Signal::new(None),
            ready_flag: Signal::new(false),
            next_toast: Signal::new(0),
            remember: Signal::new(true),
            shell: Signal::new(ShellLayout::initial(None)),
            nav_open: Signal::new(false),
            active: Signal::new(None),
            lucide: Signal::new(None),
            unsaved: Signal::new(false),
            leaving: Signal::new(None),
            kept_codes: Signal::new(vec![]),
            two_factor_offer: Signal::new(false),
        }
    }

    pub fn provide() -> AppState {
        let st = use_context_provider(|| {
            AppState::blank(Route::parse(&current_path()), language::first())
        });
        use_context_provider(|| LoadedIcons(st.lucide));
        let text_percent = use_memo(move || st.text_percent());
        use_context_provider(|| TableHost {
            active: st.active,
            storage_key: Callback::new(move |name: String| prefs::key(st, &name)),
            text_percent,
        });
        use_context_provider(|| Shell {
            navigate: Callback::new(move |to: Route| st.navigate(to)),
            aside_available: Callback::new(move |()| st.panel() != Panel::NOTHING),
            aside_open: Callback::new(move |()| st.shell.read().aside_open),
            toggle_aside: Callback::new(move |()| st.toggle_aside()),
            open_aside: Callback::new(move |()| st.open_aside()),
            close_aside: Callback::new(move |()| st.close_aside()),
        });
        use_context_provider(|| {
            Announcer::new(Callback::new(move |(text, error): (String, bool)| {
                st.announce(text, error)
            }))
        });
        st
    }

    /// A state for a unit test, with nothing read and nobody signed in (needs a running Dioxus scope).
    #[cfg(test)]
    pub fn for_test() -> AppState {
        AppState::blank(Route::parse("/"), "en".into())
    }

    /// Run `f` with a state for a unit test inside a running Dioxus scope (what signals and `spawn` need). Tasks it spawns never run.
    #[cfg(test)]
    pub fn in_test_scope<R>(f: impl FnOnce(AppState) -> R) -> R {
        fn app() -> Element {
            rsx! {}
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild(&mut dioxus::core::NoOpMutations);
        dom.in_scope(ScopeId::APP, || f(AppState::for_test()))
    }

    pub fn ready(&self) -> bool {
        *self.ready_flag.read()
    }
    pub fn signed_in(&self) -> bool {
        self.session.read().is_some() && self.me.read().is_some()
    }
    pub fn route(&self) -> Route {
        self.route.read().clone()
    }
    /// The access token for a call to the API. Read without following it: every page's read calls the API, and a renewed token must
    /// not load each page again (that put the stored values back over what the person had typed, issue #556). Whether someone is
    /// signed in is followed by [`AppState::signed_in`].
    pub fn token(&self) -> Option<Session> {
        self.session.peek().clone()
    }

    /// Open an item of a collection in its form (the "Open" of a linked item).
    pub fn open_item(self, collection: &str, id: headla_core::Key) {
        self.navigate(Route::item_of(collection, id));
    }

    pub fn bump(mut self) {
        let v = *self.version.peek();
        self.version.set(v + 1);
    }

    /// The sidebar button and the `[` key: collapse or expand it, or, on a
    /// phone, slide the menu in or out.
    pub fn toggle_nav(self) {
        let (mut shell, mut open) = (self.shell, self.nav_open);
        if layout::is_phone(prefs::window_width()) {
            let next = !*open.peek();
            open.set(next);
        } else {
            let next = shell.peek().toggle_nav();
            shell.set(next);
        }
    }

    /// Escape where the menu or the panel slides over the page: slide the menu out, else the right panel (nothing happens when neither is open).
    pub fn close_overlay(self) {
        let mut open = self.nav_open;
        if *open.peek() {
            open.set(false);
        } else if layout::panel_is_overlay(prefs::window_width()) && self.shell.peek().aside_open {
            self.toggle_aside();
        }
    }

    /// What the right panel shows on the current page (nothing on a page the person may not use, issue #544).
    pub fn panel(&self) -> Panel {
        let route = self.route();
        if !self.may(&route.needs()) {
            return Panel::NOTHING;
        }
        route.panel(self.is_single_item(&route))
    }

    /// Is the page the one item of a single-item collection? It is an item page, not a list.
    pub fn is_single_item(&self, route: &Route) -> bool {
        match route {
            Route::Items(items::Route::List(c)) => self
                .schema
                .read()
                .as_ref()
                .and_then(|s| s.collection(c).map(|c| c.is_single))
                .unwrap_or(false),
            _ => false,
        }
    }

    /// The page header's panel button and the `]` key (a page without a panel ignores them).
    pub fn toggle_aside(self) {
        if self.panel() == Panel::NOTHING {
            return;
        }
        let mut shell = self.shell;
        let next = shell.peek().toggle_aside();
        shell.set(next);
    }

    /// Close the right panel: an item was opened, and the panel would only narrow its page (on a phone it would cover it).
    pub fn close_aside(self) {
        let mut shell = self.shell;
        let next = shell.peek().close_aside();
        if next != *shell.peek() {
            shell.set(next);
        }
    }

    /// Open the right panel (a row was clicked), and remember it.
    pub fn open_aside(self) {
        if self.panel() == Panel::NOTHING {
            return;
        }
        let mut shell = self.shell;
        let next = shell.peek().open_aside();
        if next != *shell.peek() {
            shell.set(next);
        }
    }

    /// Show the outcome of a change: a toast, and reload page data on success.
    pub fn report<T>(self, result: Result<T, String>, done: &str) -> bool {
        match result {
            Ok(_) => {
                self.notify(done, false);
                self.bump();
                true
            }
            Err(e) => {
                self.notify(e, true);
                false
            }
        }
    }
}

/// Data a page reads with `load`, read again whenever a write changes the data (`AppState::version`).
pub fn use_fresh<T: 'static, F: std::future::Future<Output = T> + 'static>(
    mut load: impl FnMut(AppState) -> F + 'static,
) -> Resource<T> {
    let st = use_context::<AppState>();
    use_resource(move || {
        let read = load(st);
        async move {
            let _ = (st.version)();
            read.await
        }
    })
}
