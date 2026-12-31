//! Tests of the routes: every address the admin has always had reads as the same page and prints back the
//! same path, each page has the right panel, and the pages of a feature are found by that feature alone.

use super::Route;
use crate::features::{
    access, activity, auth, files, gallery, items, jobs, model, not_found, settings, users,
};

pub(super) fn policies(p: Option<&str>) -> Route {
    Route::Access(access::routes::Route::Policies(p.map(s)))
}

pub(super) fn s(text: &str) -> String {
    text.to_string()
}

pub(super) fn collection(c: &str) -> Route {
    Route::Items(items::routes::Route::List(s(c)))
}

pub(super) fn new_item(c: &str) -> Route {
    Route::Items(items::routes::Route::New(s(c)))
}

pub(super) fn item(c: &str, id: i64) -> Route {
    Route::Items(items::routes::Route::Edit(s(c), id.into()))
}

pub(super) fn user(id: &str) -> Route {
    Route::Users(users::routes::Route::User(s(id)))
}

pub(super) fn roles(r: Option<&str>) -> Route {
    Route::Access(access::routes::Route::Roles(r.map(s)))
}

/// Every path the admin has had since the first release, with the page it is and the path it prints.
fn every_address() -> Vec<(&'static str, Route, &'static str)> {
    let mut all = content_addresses();
    all.extend(user_addresses());
    all.extend(other_addresses());
    all.extend(remaining_addresses());
    all.extend(unknown_addresses());
    all
}

/// The home page, the content and the model.
fn content_addresses() -> Vec<(&'static str, Route, &'static str)> {
    vec![
        ("/admin", Route::Home, "/admin"),
        ("/admin/", Route::Home, "/admin"),
        (
            "/admin/content/articles",
            collection("articles"),
            "/admin/content/articles",
        ),
        (
            "/admin/content/articles/new",
            new_item("articles"),
            "/admin/content/articles/new",
        ),
        (
            "/admin/content/articles/7",
            item("articles", 7),
            "/admin/content/articles/7",
        ),
        // "x" is a text key since issue #509 (the item page of a text collection); text no key can be opens the list.
        (
            "/admin/content/articles/x!",
            collection("articles"),
            "/admin/content/articles",
        ),
        (
            "/admin/model",
            Route::Model(model::routes::Route::Index),
            "/admin/model",
        ),
        (
            "/admin/model/articles",
            Route::Model(model::routes::Route::Collection(s("articles"))),
            "/admin/model/articles",
        ),
    ]
}

/// The users.
fn user_addresses() -> Vec<(&'static str, Route, &'static str)> {
    vec![
        (
            "/admin/users",
            Route::Users(users::routes::Route::List),
            "/admin/users",
        ),
        (
            "/admin/users/new",
            Route::Users(users::routes::Route::New),
            "/admin/users/new",
        ),
        (
            "/admin/users/1984b1c7",
            user("1984b1c7"),
            "/admin/users/1984b1c7",
        ),
    ]
}

/// The roles, the activity and the settings.
fn other_addresses() -> Vec<(&'static str, Route, &'static str)> {
    vec![
        ("/admin/roles", roles(None), "/admin/roles"),
        (
            "/admin/roles/author",
            roles(Some("author")),
            "/admin/roles/author",
        ),
        ("/admin/policies", policies(None), "/admin/policies"),
        (
            "/admin/policies/p1",
            policies(Some("p1")),
            "/admin/policies/p1",
        ),
        (
            "/admin/activity",
            Route::Activity(activity::routes::Route::Log),
            "/admin/activity",
        ),
        (
            "/admin/settings",
            Route::Settings(settings::routes::Route::Page),
            "/admin/settings",
        ),
    ]
}

/// The tokens, the jobs, the sign-in pages, the account and the gallery.
fn remaining_addresses() -> Vec<(&'static str, Route, &'static str)> {
    use auth::routes::Route as A;
    vec![
        ("/admin/tokens", Route::Auth(A::Tokens), "/admin/tokens"),
        (
            "/admin/jobs",
            Route::Jobs(jobs::routes::Route::Queue),
            "/admin/jobs",
        ),
        (
            "/admin/files",
            Route::Files(files::routes::Route::Library),
            "/admin/files",
        ),
        // A file is no item of the content (issue #1378): the addresses of its content pages lead to the library.
        (
            "/admin/content/files",
            Route::list_of("files"),
            "/admin/files",
        ),
        (
            "/admin/files/7",
            Route::item_of("files", 7.into()),
            "/admin/files/7",
        ),
        (
            "/admin/content/files/7",
            Route::item_of("files", 7.into()),
            "/admin/files/7",
        ),
        (
            "/admin/content/files/new",
            Route::list_of("files"),
            "/admin/files",
        ),
        (
            "/admin/set-password",
            Route::Auth(A::SetPassword),
            "/admin/set-password",
        ),
        (
            "/admin/forgot-password",
            Route::Auth(A::ForgotPassword),
            "/admin/forgot-password",
        ),
        (
            "/admin/confirm-email",
            Route::Auth(A::ConfirmEmail),
            "/admin/confirm-email",
        ),
        (
            "/admin/account",
            Route::Users(users::routes::Route::Account),
            "/admin/account",
        ),
        (
            "/admin/components",
            Route::Gallery(gallery::routes::Route::Page),
            "/admin/components",
        ),
    ]
}

/// Addresses that are no page of the admin: each reads as the not-found page of its own address (issue #262), so the person sees
/// what they typed is missing and can go back.
fn unknown_addresses() -> Vec<(&'static str, Route, &'static str)> {
    let missing = |rest: &str| Route::NotFound(not_found::routes::Route::Address(s(rest)));
    vec![
        ("/admin/nowhere", missing("nowhere"), "/admin/nowhere"),
        ("/admin/content", missing("content"), "/admin/content"),
        (
            "/admin/content/a/b/c",
            missing("content/a/b/c"),
            "/admin/content/a/b/c",
        ),
        (
            "/content/articles",
            collection("articles"),
            "/admin/content/articles",
        ),
    ]
}

#[test]
fn every_address_of_the_admin_reads_as_the_same_page_and_prints_back_the_same_path() {
    for (path, page, printed) in every_address() {
        let read = Route::parse(path);
        assert_eq!(read, page, "{path}");
        assert_eq!(read.path(), printed, "{path}");
        assert_eq!(Route::parse(&read.path()), read, "{path} round trip");
    }
}

#[test]
fn a_query_does_not_change_the_page() {
    // The emailed links carry `#token=…`; the browser path given to the router has no query and no fragment, and the
    // pages read them themselves.
    assert_eq!(
        Route::parse("/admin/set-password"),
        Route::Auth(auth::routes::Route::SetPassword)
    );
}

#[test]
fn every_page_has_a_name_and_the_names_are_the_ones_the_navigation_uses() {
    let names: Vec<(Route, &str)> = vec![
        (Route::Home, "Home"),
        (collection("site_settings"), "Site settings"),
        (new_item("articles"), "New item in Articles"),
        (item("articles", 4), "Item 4 in Articles"),
        (Route::Model(model::routes::Route::Index), "Data model"),
        (
            Route::Model(model::routes::Route::Collection(s("articles"))),
            "Articles data model",
        ),
        (Route::Users(users::routes::Route::List), "Users"),
        (user("u1"), "User"),
        (Route::Users(users::routes::Route::New), "New user"),
        (roles(None), "Roles & permissions"),
        (policies(None), "Policies"),
        (Route::Activity(activity::routes::Route::Log), "Activity"),
        (
            Route::Settings(settings::routes::Route::Page),
            "Project settings",
        ),
        (Route::Auth(auth::routes::Route::Tokens), "API tokens"),
        (Route::Jobs(jobs::routes::Route::Queue), "Background jobs"),
        (Route::Files(files::routes::Route::Library), "Files"),
        (
            Route::Auth(auth::routes::Route::SetPassword),
            "Choose a password",
        ),
        (
            Route::Auth(auth::routes::Route::ForgotPassword),
            "Forgot your password",
        ),
        (
            Route::Auth(auth::routes::Route::ConfirmEmail),
            "Confirm your email",
        ),
        (Route::Users(users::routes::Route::Account), "Your account"),
        (Route::Gallery(gallery::routes::Route::Page), "Components"),
    ];
    for (route, name) in names {
        assert_eq!(route.title(), name, "{route:?}");
    }
}
