//! The application shell: a header on top, a collapsible sidebar on the left,
//! the page in the middle and a context panel on the right. The layout is
//! remembered per user; on phones the sidebar slides in over the page.

pub(crate) mod aside;
pub(crate) mod groups;
mod header;
mod hub;
mod icon_set;
mod language_menu;
mod leave;
mod nav;
mod shortcuts;
mod sidebar;
mod skip;
mod theme_menu;

use crate::app::state::layout::{self, ShellLayout};
use crate::app::state::{home_target, prefs, AppState};
use crate::features::auth::TwoFactorOffer;
use crate::router::{Panel, Route};
use aside::Aside;
use dioxus::prelude::*;
use header::Header;
#[cfg(test)]
pub(crate) use hub::test_ids as hub_test_ids;
use hub::HubFrame;
use icon_set::use_icon_set;
use leave::LeaveGuard;
use shortcuts::use_shortcuts;
use sidebar::Sidebar;
use skip::SkipLink;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Local-storage name of the layout.
const LAYOUT_KEY: &str = "layout";

/// Load the saved layout once, then save every change.
fn use_remembered_layout(st: AppState) {
    use_hook(move || {
        let saved = prefs::load::<ShellLayout>(&prefs::key(st, LAYOUT_KEY));
        let mut shell = st.shell;
        shell.set(ShellLayout::initial_for(
            saved,
            layout::panel_is_overlay(prefs::window_width()),
        ));
    });
    let first = use_hook(|| Rc::new(Cell::new(true)));
    use_effect(move || {
        let layout = *st.shell.read();
        if first.replace(false) {
            return;
        }
        // Where the panel slides over the page, only the sidebar choice is saved: the panel choice of wide windows stays.
        let key = prefs::key(st, LAYOUT_KEY);
        let saved = prefs::load::<ShellLayout>(&key);
        let overlay = layout::panel_is_overlay(prefs::window_width());
        prefs::save(&key, &layout.for_saving(saved, overlay));
    });
}

/// Open the first collection on the home page; close the phone menu and
/// forget the selected row when the page changes.
fn use_route_effects(st: AppState) {
    use_effect(move || {
        if *st.route.read() == Route::Home {
            let schema = st.schema.read();
            let first = schema.as_ref().and_then(|s| s.first_collection());
            let abilities = st.abilities.read().is_some();
            if let Some(to) = home_target(schema.is_some(), abilities, first, &|n| st.may(n)) {
                drop(schema);
                st.replace(to);
            }
        }
    });
    // The selected row belongs to its page: it goes when the page changes
    // (picking another role on the roles page keeps it).
    let last = use_hook(|| Rc::new(RefCell::new(String::new())));
    use_effect(move || {
        let page = st.route.read().page();
        let (mut open, mut active) = (st.nav_open, st.active);
        open.set(false);
        if last.replace(page.clone()) != page {
            active.set(None);
        }
    });
}

#[component]
pub fn AppShell(children: Element) -> Element {
    let st = use_context::<AppState>();
    use_remembered_layout(st);
    use_icon_set(st);
    use_shortcuts(st);
    use_route_effects(st);
    let layout = *st.shell.read();
    let panel_open = layout.aside_open && st.panel() != Panel::NOTHING;
    let nav_open = *st.nav_open.read();
    let class = format!(
        "shell{}{}{}",
        if layout.nav_collapsed {
            " nav-collapsed"
        } else {
            ""
        },
        if panel_open { " aside-open" } else { "" },
        if nav_open { " nav-open" } else { "" },
    );
    rsx! {
        div { class: "{class}", "data-testid": "app-shell",
            SkipLink {}
            Header {}
            Sidebar {}
            if nav_open {
                div { class: "scrim", "data-testid": "nav-scrim", onclick: move |_| { let mut o = st.nav_open; o.set(false); } }
            }
            if panel_open {
                div { class: "scrim aside-scrim", "data-testid": "aside-scrim", onclick: move |_| st.toggle_aside() }
            }
            main { id: "content", tabindex: "-1", class: "main", "data-testid": "app-main", TwoFactorOffer {} HubFrame { {children} } }
            Aside {}
            LeaveGuard {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{access, items, users};

    #[test]
    fn picking_another_role_stays_on_the_page_others_do_not() {
        assert_eq!(
            Route::Access(access::Route::Roles(None)).page(),
            Route::Access(access::Route::Roles(Some("a".into()))).page()
        );
        assert_ne!(
            Route::Users(users::Route::List).page(),
            Route::Users(users::Route::User("u1".into())).page()
        );
        assert_ne!(
            Route::Items(items::Route::List("a".into())).page(),
            Route::Items(items::Route::Edit("a".into(), 1.into())).page()
        );
    }
}
