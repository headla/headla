//! Signing in and out. The access token lives in memory only: nothing about the session is
//! written to `localStorage` or `sessionStorage` (OWASP Session Management Cheat Sheet, "HTML5
//! Web Storage API": any script of the page could read it there). The long-lived refresh token
//! is an `HttpOnly` cookie that the browser keeps and scripts cannot read; the admin only asks
//! the server for a new access token (`/auth/refresh`) when it starts and when one runs out.

use super::{AppState, Schema};
use crate::api::{first_token, panel_refusal, refuses_the_session, Refused};
use crate::features::auth::api as auth_api;
use crate::features::settings::api as settings_api;
use crate::features::users::api as users_api;
use crate::features::{auth, files, model, settings, users};
use crate::i18n::{isolate, t};
use crate::router::{Need, Route};
use dioxus::prelude::*;

/// What the admin holds of a session: the short-lived access token, in memory.
#[derive(Clone, PartialEq, Debug)]
pub struct Session {
    pub access_token: String,
}

impl AppState {
    /// Keep (or forget) the access token.
    pub fn save_session(mut self, s: Option<Session>) {
        self.session.set(s);
    }

    /// Does this person still have to set up two-factor sign-in (a role of theirs requires
    /// it)? Until they have, the server only answers the setup, so nothing else is loaded.
    pub fn two_factor_pending(self) -> bool {
        self.me
            .read()
            .as_ref()
            .is_some_and(|m| m.two_factor_setup_required)
    }

    /// Load the user, project name and schema after signing in (or after the setup of
    /// two-factor sign-in lifted the limit).
    pub async fn load_all(mut self) -> Result<(), Refused> {
        let me = users_api::me(self).await?;
        if me.two_factor_setup_required {
            self.me.set(Some(me));
            return Ok(());
        }
        if let Ok((name, demo)) = settings_api::project_info(self).await {
            self.project.set(name);
            self.demo.set(demo);
        }
        self.reload_schema().await;
        // The zone before the screen shows the person, so the first screen writes every time in it (review 2 of issue #109).
        AppState::read_project_zone().await;
        // Last: this switches the screen from the login page to the shell.
        self.show_person(me);
        Ok(())
    }

    /// Read the data model and what the person may do again (a new collection brings its own privileges).
    pub async fn reload_schema(mut self) {
        self.reload_abilities().await;
        match Schema::load(self).await {
            Ok(s) => self.schema.set(Some(s)),
            Err(e) => self.notify(
                t!(
                    "state-auth-could-not-load-collections",
                    e = isolate(&e.to_string())
                ),
                true,
            ),
        }
        self.bump();
    }

    /// At start: a refresh cookie from an earlier visit gives a new access token. An error is why the server could not be asked (it is
    /// busy or could not be reached): that says nothing about the session, so the page tells it and asks again when the person wants to.
    /// Without a session, or with a refused one, there is no error, and the sign-in page follows (issue #1948).
    pub async fn restore(mut self) -> Result<(), String> {
        let told = self.return_to_session().await;
        self.ready_flag.set(true);
        told
    }

    async fn return_to_session(mut self) -> Result<(), String> {
        let Some(access_token) = first_token().await? else {
            return Ok(());
        };
        self.session.set(Some(Session { access_token }));
        if let Err(refused) = self.load_all().await {
            // A session that ended meanwhile is let go of by the renewal its request asked for.
            let over = self.token().is_none() || refuses_the_session(refused.status);
            self.save_session(None);
            self.me.set(None);
            return if over { Ok(()) } else { Err(refused.message) };
        }
        if auth::arrive(self) {
            // Back from a provider's page: the account page is where linking and unlinking happen.
            self.replace(Route::Users(users::Route::Account));
        }
        Ok(())
    }

    /// Sign in. `Ok(false)` means the account has two-factor sign-in and a code is needed:
    /// call again with `otp`.
    pub async fn sign_in(
        mut self,
        (email, password): (&str, &str),
        otp: Option<&str>,
        remember: bool,
    ) -> Result<bool, Refused> {
        self.remember.set(remember);
        panel_refusal::clear();
        let s = match auth_api::session::login((email, password), otp, remember).await? {
            auth_api::session::SignIn::Done(s) => s,
            auth_api::session::SignIn::NeedsCode => return Ok(false),
        };
        self.adopt(s).await.map_err(Refused::plain)?;
        Ok(true)
    }

    /// Take a session that was just given (a sign-in, or the code of a provider's sign-in): load what the person sees, and go to the
    /// first page.
    pub async fn adopt(self, s: Session) -> Result<(), String> {
        self.save_session(Some(s));
        // Recovery codes kept for the sign-in page are not shown any longer (#889).
        self.forget_codes();
        panel_refusal::clear();
        if let Err(e) = self.load_all().await {
            self.save_session(None);
            return Err(e.message);
        }
        if self.route() == Route::Home && !self.two_factor_pending() {
            let first = self
                .schema
                .peek()
                .as_ref()
                .and_then(|s| s.first_collection());
            self.replace(start_page(first, &|n| self.may(n)));
        }
        Ok(())
    }

    /// Sign out: the server ends the session, removes the cookie and asks the browser to clear
    /// its storage; the admin forgets everything it holds.
    pub async fn sign_out(mut self) {
        let _ = auth_api::session::logout().await;
        // The server clears the browser's storage; the page goes back to following the system.
        crate::theme::apply(&headla_core::users::theme::Preferences::default());
        crate::theme::apply_reading(&headla_core::users::reading::Reading::default());
        self.forget_choices();
        self.me.set(None);
        // The next person on this browser starts in its own zone, not the zone of the one before (review 2 of issue #109).
        super::zone::forget_zones();
        self.forget_abilities();
        self.schema.set(None);
        self.save_session(None);
    }
}

/// The first page after sign-in (issue #544): the first collection the person sees; with none, the first of the data model (where a new
/// project starts), the media library (issue #1895), the project's settings and the person's own account that they may use, so nobody lands on
/// a page they may not open.
pub fn start_page(first: Option<String>, may: &dyn Fn(&Need) -> bool) -> Route {
    if let Some(c) = first {
        return Route::list_of(&c);
    }
    [
        Route::Model(model::Route::Index),
        Route::Files(files::Route::Library),
        Route::Settings(settings::Route::Page),
    ]
    .into_iter()
    .find(|r| may(&r.needs()))
    .unwrap_or(Route::Users(users::Route::Account))
}

/// Where the home page goes once the schema (and, with no collection to open, the abilities) are read (issue #1847): `None` while
/// something is still unread, so the page waits; a project whose only collection is the files lands on the first page the person may use.
pub fn home_target(
    schema_read: bool,
    abilities_read: bool,
    first: Option<String>,
    may: &dyn Fn(&Need) -> bool,
) -> Option<Route> {
    if !schema_read || (first.is_none() && !abilities_read) {
        return None;
    }
    Some(start_page(first, may))
}

#[cfg(test)]
mod home_tests {
    use super::*;

    // Issue #1847. No closest test: `start_page` has none, and the home effect of the shell had none.
    #[test]
    fn home_waits_for_what_it_needs_and_then_never_stays_empty() {
        let yes = |_: &Need| true;
        assert_eq!(home_target(false, true, None, &yes), None);
        assert_eq!(home_target(true, false, None, &yes), None);
        assert_eq!(
            home_target(true, false, Some("articles".into()), &yes),
            Some(Route::list_of("articles"))
        );
        // Only the files exist: no first collection, still a page.
        assert_eq!(
            home_target(true, true, None, &yes),
            Some(Route::Model(model::Route::Index))
        );
        // The same project for a person who may use only the files, and for one who may use nothing (issue #1895).
        let files_only = |n: &Need| *n == Need::on(headla_core::files::COLLECTION, "select");
        assert_eq!(
            home_target(true, true, None, &files_only),
            Some(Route::Files(files::Route::Library))
        );
        assert_eq!(
            home_target(true, true, None, &|_| false),
            Some(Route::Users(users::Route::Account))
        );
    }
}
