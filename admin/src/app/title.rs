//! The title of the page (WCAG 2.2 SC 2.4.2 Page Titled, level A): `Page - Project - Headla`, for
//! example `Users - Headla Demo - Headla`, set on every route change, also on the sign-in, set-up,
//! forgot-password and set-password pages. The title shows in the tab, in the history and in the
//! list of windows, and a screen reader says it when the page loads. The pure part (the words) is
//! here and tested; `set` writes it to the document.

use crate::app::state::Schema;
use crate::i18n::t;
use crate::router::Route;

/// The name of the brand, the last part of every title.
pub const BRAND: &str = "Headla";

/// What a page is called, as the navigation calls it where there is a link to it (the feature that owns
/// the page says: `Screen::title`).
pub fn page_name(route: &Route) -> String {
    route.title()
}

/// `Page - Project - Headla`; without a project name (not known yet, or the project is just called
/// Headla) `Page - Headla`.
pub fn compose(page: &str, project: &str) -> String {
    let project = project.trim();
    if project.is_empty() || project.eq_ignore_ascii_case(BRAND) {
        format!("{page} - {BRAND}")
    } else {
        format!("{page} - {project} - {BRAND}")
    }
}

/// What the app shows now: it is loading, a page of the admin, or one of the pages before signing in.
#[derive(Debug, Clone, PartialEq)]
pub enum Screen {
    Loading,
    /// A page of the admin or an emailed link's page.
    Page(Route),
    /// The server could not say whether an earlier visit left a session (issue #1948).
    Unanswered,
    /// The first-run set-up.
    Setup,
    /// The sign-in page.
    SignIn,
}

/// The title of a screen; when the collections are known a page of items is called by the names its collection gives (issue #316).
pub fn title_in(screen: &Screen, project: &str, schema: Option<&Schema>) -> String {
    let page = match screen {
        Screen::Loading => t!("app-title-loading").to_string(),
        Screen::Page(Route::Items(route)) => {
            match schema.and_then(|s| s.collection(route.collection())) {
                Some(info) => route.title_in(info),
                None => page_name(&Route::Items(route.clone())),
            }
        }
        Screen::Page(route) => page_name(route),
        Screen::Unanswered => t!("auth-unanswered-title").to_string(),
        Screen::Setup => t!("app-title-set-up").to_string(),
        Screen::SignIn => t!("app-title-sign-in").to_string(),
    };
    compose(&page, project)
}

/// Write the title to the document.
pub fn set(title: &str) {
    crate::platform::dom::set_title(title);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{
        access, activity, auth, automations, files, gallery, items, jobs, model, settings, users,
    };

    #[test]
    fn a_title_is_page_project_and_brand() {
        assert_eq!(
            compose("Users", "Headla Demo"),
            "Users - Headla Demo - Headla"
        );
        assert_eq!(compose("Users", ""), "Users - Headla");
        assert_eq!(
            compose("Users", " headla "),
            "Users - Headla",
            "no 'Headla - Headla'"
        );
    }

    #[test]
    fn every_kind_of_page_has_its_own_name_and_the_pages_differ() {
        let routes = [
            Route::Home,
            Route::Items(items::Route::List("articles".into())),
            Route::Items(items::Route::New("articles".into())),
            Route::Items(items::Route::Edit("articles".into(), 7.into())),
            Route::Model(model::Route::Index),
            Route::Model(model::Route::Collection("articles".into())),
            Route::Users(users::Route::List),
            Route::Users(users::Route::User("u1".into())),
            Route::Users(users::Route::New),
            Route::Access(access::Route::Roles(None)),
            Route::Activity(activity::Route::Log),
            Route::Settings(settings::Route::Page),
            Route::Auth(auth::Route::Tokens),
            Route::Jobs(jobs::Route::Queue),
            Route::Automations(automations::Route::Webhooks),
            Route::Automations(automations::Route::Webhook("w1".into())),
            Route::Files(files::Route::Library),
            Route::Auth(auth::Route::SetPassword),
            Route::Auth(auth::Route::ForgotPassword),
            Route::Auth(auth::Route::ConfirmEmail),
            Route::Users(users::Route::Account),
            Route::Gallery(gallery::routes::Route::Page),
        ];
        let mut names: Vec<String> = routes.iter().map(page_name).collect();
        assert!(names.iter().all(|n| !n.trim().is_empty()));
        names.sort();
        names.dedup();
        assert_eq!(
            names.len(),
            routes.len(),
            "two routes share a name: {names:?}"
        );
        assert_eq!(
            page_name(&Route::Items(items::Route::List("site_settings".into()))),
            "Site settings"
        );
        assert_eq!(
            page_name(&Route::Items(items::Route::Edit(
                "articles".into(),
                7.into()
            ))),
            "Item 7 in Articles"
        );
    }

    #[test]
    fn the_screens_before_signing_in_are_titled_too() {
        let project = "Headla Demo";
        assert_eq!(
            title_in(&Screen::SignIn, project, None),
            "Sign in - Headla Demo - Headla"
        );
        assert_eq!(title_in(&Screen::Setup, "", None), "Set up - Headla");
        assert_eq!(
            title_in(&Screen::Unanswered, "", None),
            "Couldn’t open the admin - Headla"
        );
        assert_eq!(
            title_in(&Screen::Loading, project, None),
            "Loading - Headla Demo - Headla"
        );
        assert_eq!(
            title_in(
                &Screen::Page(Route::Auth(auth::Route::ForgotPassword)),
                project,
                None
            ),
            "Forgot your password - Headla Demo - Headla"
        );
        // A page of items is called by the names its collection gives, once the collections are known (issue #316).
        let articles = crate::app::state::CollectionInfo {
            name: "articles".into(),
            singular: "Article".into(),
            ..Default::default()
        };
        let schema = Schema {
            collections: vec![articles],
            ..Default::default()
        };
        let edit = Screen::Page(Route::Items(items::Route::Edit(
            "articles".into(),
            7.into(),
        )));
        assert_eq!(
            title_in(&edit, project, Some(&schema)),
            "Article 7 in Articles - Headla Demo - Headla"
        );
        let new = Screen::Page(Route::Items(items::Route::New("articles".into())));
        assert_eq!(
            title_in(&new, project, Some(&schema)),
            "New article in Articles - Headla Demo - Headla"
        );
    }
}
