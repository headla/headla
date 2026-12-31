//! The root component: follows the address bar, restores the session, and
//! shows the sign-in page or the shell.

pub mod arrival;
pub mod labels;
mod notices;
pub mod shell;
pub mod state;
pub mod title;

use crate::app::state::{AppState, Gate};
use crate::components::{IconTips, Loader, PageFrame};
use crate::features::auth::api as auth_api;
use crate::features::auth::{Login, SetupPage, UnansweredPage};
use crate::features::settings::api as settings_api;
use crate::features::{auth, not_found, users};
use crate::router::{current_path, Route};
use dioxus::prelude::*;
use notices::AppNotifications;
use shell::AppShell;
use title::Screen;

/// Follow the address bar when the browser goes back or forward.
fn follow_history(st: AppState) {
    let follower = use_coroutine(move |mut rx: UnboundedReceiver<String>| async move {
        use futures_util::StreamExt;
        while let Some(path) = rx.next().await {
            st.follow(Route::parse(&path));
        }
    });
    use_hook(move || {
        let tx = follower.tx();
        crate::platform::history::on_pop(move || {
            let _ = tx.unbounded_send(current_path());
        });
    });
}

/// The page to show: a person who has to set up two-factor sign-in gets only their account page.
fn shown(st: AppState) -> Route {
    if st.two_factor_pending() {
        Route::Users(users::Route::Account)
    } else {
        st.route()
    }
}

/// The pages an emailed link leads to open without signing in.
fn is_public(route: &Route) -> bool {
    matches!(
        route,
        Route::Auth(auth::Route::SetPassword)
            | Route::Auth(auth::Route::ForgotPassword)
            | Route::Auth(auth::Route::ConfirmEmail)
    )
}

/// The page of `route` for the signed-in person: the page when they have what it needs, the no-access screen when they do not, and
/// an error with a way to read again when what they may do could not be read, and the loader while it is still being read (issue #544).
fn page_of(st: AppState, route: &Route) -> Element {
    match st.gate(&route.needs()) {
        Gate::Page => route.render(),
        Gate::NoAccess => rsx! { not_found::NoAccessPage { page: route.title() } },
        Gate::Failed => {
            rsx! { not_found::AbilitiesFailedPage { retry: move |_| st.retry_abilities() } }
        }
        Gate::Waiting => rsx! { Loader {} },
    }
}

/// What is on the screen, for the title of the page (WCAG 2.2 SC 2.4.2): `setup` is whether the
/// first-run set-up is needed, `None` until known, and `unanswered` whether the server could not say if there is a session.
fn screen_of(st: AppState, setup: Option<bool>, unanswered: bool) -> Screen {
    if !st.ready() || setup.is_none() {
        Screen::Loading
    } else if is_public(&st.route()) {
        Screen::Page(st.route())
    } else if st.signed_in() {
        Screen::Page(shown(st))
    } else if unanswered {
        Screen::Unanswered
    } else if setup == Some(true) {
        Screen::Setup
    } else {
        Screen::SignIn
    }
}

/// Restore the session of an earlier visit, and ask whether the first-run setup is needed (`setup`). `unanswered` is why the server could
/// not be asked; nothing more is asked of it then.
async fn begin(
    st: AppState,
    mut setup: Signal<Option<bool>>,
    mut unanswered: Signal<Option<String>>,
) {
    let failed = st.restore().await.err();
    let asked = failed.is_none();
    unanswered.set(failed);
    setup.set(Some(asked && auth_api::setup::needed(st).await));
    // The project's name is public: the title of the sign-in page has it too.
    if asked && st.project.peek().is_empty() {
        if let Ok((name, _)) = settings_api::project_info(st).await {
            let mut project = st.project;
            project.set(name);
        }
    }
}

#[component]
pub fn App() -> Element {
    let st = AppState::provide();
    labels::register_all();
    follow_history(st);
    crate::components::use_font_watch();
    // Does the project still need its first-run setup? None until known.
    let mut setup = use_signal(|| None::<bool>);
    // Restore a saved session once, and ask whether setup is needed.
    let unanswered = use_signal(|| None::<String>);
    use_hook(move || {
        spawn(begin(st, setup, unanswered));
    });
    // Not known again: the loader is shown until the server has answered.
    let again = move |()| {
        setup.set(None);
        spawn(begin(st, setup, unanswered));
    };
    let screen = screen_of(st, setup(), unanswered.read().is_some());
    let heading = title::title_in(&screen, &st.project.read(), st.schema.read().as_ref());
    use_effect(use_reactive!(|(heading,)| title::set(&heading)));
    // Every new page (and the sign-in page) takes the focus: its heading, or the first field of a form.
    arrival::use_arrival(format!("{screen:?}"), arrival::kind_of(&screen));
    if screen == Screen::Loading {
        return rsx! {
            div { class: "boot-screen", Loader {} }
            AppNotifications {}
        };
    }
    // A new language draws the whole screen again: the text is looked up when it is drawn, so a keyed fragment is the way to say so.
    let language = st.language.read().clone();
    rsx! {
        Fragment { key: "{language}",
            match screen {
                Screen::Page(route) if is_public(&route) => rsx! { {route.render()} },
                Screen::Page(route) => rsx! { AppShell { PageFrame { kind: route.kind(st.is_single_item(&route)), {page_of(st, &route)} } } },
                Screen::Unanswered => rsx! { UnansweredPage { said: unanswered().unwrap_or_default(), again } },
                Screen::Setup => rsx! { SetupPage { done: move |_| setup.set(Some(false)) } },
                Screen::SignIn | Screen::Loading => rsx! { Login {} },
            }
            AppNotifications {}
            IconTips {}
        }
    }
}
