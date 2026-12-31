//! What each page needs (issue #544). The closest test is `every_page_has_a_name_and_the_names_are_the_ones_the_navigation_uses` in
//! `router_tests.rs`, which goes over the pages the same way; that file has 249 lines and these checks would take it over the limit of
//! 300, so they have their own file, as the panels have (`router_panel_tests.rs`).

use super::tests::{collection, item, new_item, policies, roles, s};
use super::Route;
use crate::features::{files, model, not_found, settings, users};

/// The self-test step that opens, as the editor and the author, every page only an administrator may use (issue #544).
const ROLE_AREAS: &str = include_str!("../../crates/check/src/steps/access/role_areas.rs");

/// Issue #544: every page says what it needs, and what it names is a privilege the grant check knows: an action of a system resource, or
/// one of the four privileges on the collection a page of content or of the files shows.
#[test]
fn every_page_needs_a_privilege_the_server_knows_and_the_pages_of_daily_work_need_nothing() {
    use headla_wire::access_abilities::Need;
    for route in Route::samples() {
        let Need::Grant(on, privilege) = route.needs() else {
            continue;
        };
        match headla_core::resources::all()
            .into_iter()
            .find(|r| r.id == on)
        {
            Some(r) => assert!(
                r.actions.contains(&privilege),
                "{route:?}: {on} {privilege}"
            ),
            None => assert!(
                matches!(route, Route::Items(_) | Route::Files(_))
                    && headla_core::PRIVILEGES.contains(&privilege),
                "{route:?}: {on} is neither a system resource nor the collection of the page"
            ),
        }
    }
    for (route, need) in wanted_needs() {
        assert_eq!(route.needs(), need, "{route:?}");
    }
}

/// What the samples of each kind of page need, from the issue: content and files need their privilege on their collection, the pages of
/// setup a privilege on a system resource, and the account, home and not-found pages nothing.
fn wanted_needs() -> Vec<(Route, headla_wire::access_abilities::Need)> {
    use headla_wire::access_abilities::Need;
    vec![
        (collection("articles"), Need::on("articles", "select")),
        (new_item("articles"), Need::on("articles", "insert")),
        (item("articles", 4), Need::on("articles", "select")),
        (
            Route::Files(files::routes::Route::Library),
            Need::on(headla_core::files::COLLECTION, "select"),
        ),
        (
            Route::Model(model::routes::Route::Index),
            Need::on("headla:schema", "select"),
        ),
        (
            Route::Users(users::routes::Route::New),
            Need::on("headla:users", "insert"),
        ),
        (roles(Some("r1")), Need::on("headla:roles", "select")),
        (policies(Some("p1")), Need::on("headla:roles", "update")),
        (
            Route::Settings(settings::routes::Route::Page),
            Need::on("headla:settings", "select"),
        ),
        (Route::Users(users::routes::Route::Account), Need::Anyone),
        (Route::Home, Need::Anyone),
        (
            Route::NotFound(not_found::routes::Route::Address(s("x"))),
            Need::Anyone,
        ),
    ]
}

/// Issue #544: after sign-in a person lands on a page they may use. The closest test is the one above, which checks what each page needs;
/// this one checks the choice of the first page from those needs, a different question, so it is a test of its own.
#[test]
fn the_first_page_after_sign_in_is_one_the_person_may_use() {
    use crate::app::state::start_page;
    use headla_wire::access_abilities::Need;
    let all = |_: &Need| true;
    let none = |n: &Need| *n == Need::Anyone;
    let settings_only =
        |n: &Need| *n == Need::Anyone || *n == Need::on("headla:settings", "select");
    assert_eq!(
        start_page(Some(s("articles")), &none),
        collection("articles")
    );
    assert_eq!(
        start_page(None, &all),
        Route::Model(model::routes::Route::Index)
    );
    assert_eq!(
        start_page(None, &settings_only),
        Route::Settings(settings::routes::Route::Page)
    );
    // Issue #1895: the media library is the first page of a person who works with the files only, and comes before the settings.
    let files = |n: &Need| *n == Need::on(headla_core::files::COLLECTION, "select");
    for may in [&files as &dyn Fn(&Need) -> bool, &|n| {
        files(n) || settings_only(n)
    }] {
        assert_eq!(
            start_page(None, may),
            Route::Files(files::routes::Route::Library)
        );
    }
    assert_eq!(
        start_page(None, &none),
        Route::Users(users::routes::Route::Account)
    );
}

/// Review of #544: the self-test step `role-areas` opens the address of every page only an administrator may use (a page that needs a
/// privilege on a system resource), detail pages too, so a new page fails here until the step opens it as the editor and the author. Only
/// the entries of its array `CLOSED` count, not the same text in a comment or elsewhere, and the step must go over that array. The closest
/// test is the first of this file, which goes over the same pages; it is near the limit of 50 lines, so this is a test of its own.
#[test]
fn the_self_test_opens_every_page_only_an_administrator_may_use() {
    use headla_wire::access_abilities::Need;
    let opened = closed_entries(ROLE_AREAS);
    let unopened: Vec<(String, String)> = Route::samples()
        .into_iter()
        .filter(|r| matches!(r.needs(), Need::Grant(on, _) if on.starts_with("headla:")))
        .map(|r| (r.path(), r.title()))
        .filter(|page| !opened.contains(page))
        .collect();
    assert!(
        unopened.is_empty(),
        "CLOSED in role_areas.rs does not list {unopened:#?}"
    );
    assert!(
        ROLE_AREAS
            .lines()
            .any(|l| l.trim() == "for page in CLOSED {"),
        "the step no longer opens every page of CLOSED"
    );
}

/// Issue #623: the self-test step `role-areas` names the pages of the Settings hub in its list `HUB` (test ids, in the order the hub lists
/// them) instead of counting them, so a new hub page fails here until the step names it, and a swapped page does too. The closest test is
/// the one above, which ties `CLOSED` to the route registry; `HUB` is tied to the navigation entries, a different source, so it is a test
/// of its own.
#[test]
fn the_self_test_names_every_page_of_the_hub() {
    let named = hub_entries(ROLE_AREAS);
    // Two empty lists are equal: a reader that finds nothing (the array moved or was reformatted) must not pass.
    assert!(
        !named.is_empty(),
        "no entry of HUB was read from role_areas.rs"
    );
    assert_eq!(
        named,
        crate::app::shell::hub_test_ids(),
        "HUB in role_areas.rs differs from the pages of the hub"
    );
    assert!(
        !ROLE_AREAS.contains("hub.len() !="),
        "the step still compares the hub with a fixed number"
    );
}

/// The reader of `HUB` takes only the live test ids of that array: not a commented-out one, not the same text outside the array.
/// The closest test is the one above, which uses this reader; it cannot hold these made-up sources as well, so it is a test of its own.
#[test]
fn only_the_live_entries_of_hub_count() {
    let source = r#"// "a",
const OTHER: [&str; 1] = ["b"];
pub(super) const HUB: [&str; 2] = [
    "c",
    // "d",
    "e",
];
const AFTER: [&str; 1] = [
    "f",
];
"#;
    assert_eq!(hub_entries(source), vec!["c", "e"]);
}

/// The test ids of the array `HUB` in `source`, one per line as `rustfmt` writes them; commented lines are left out.
fn hub_entries(source: &str) -> Vec<String> {
    array_body(source, "HUB")
        .lines()
        .filter_map(|line| Some(s(line.trim().strip_prefix('"')?.strip_suffix("\",")?)))
        .collect()
}

/// The text between the brackets of the array `name` in `source` (empty when there is none).
fn array_body<'a>(source: &'a str, name: &str) -> &'a str {
    source
        .split_once(&format!("const {name}:"))
        .and_then(|(_, rest)| rest.split_once("= ["))
        .and_then(|(_, rest)| rest.split_once("\n];"))
        .map_or("", |(body, _)| body)
}

/// The reader of `CLOSED` takes only the live entries of that array: not a commented-out entry, not the same text outside the array.
/// The closest test is the one above, which uses this reader; it cannot hold these made-up sources as well, so they are a test of its own.
#[test]
fn only_the_live_entries_of_closed_count() {
    let source = r#"// ("/admin/a", "A")
const OTHER: [(&str, &str); 1] = [("/admin/b", "B")];
pub(super) const CLOSED: [(&str, &str); 2] = [
    ("/admin/c", "C"),
    // ("/admin/d", "D"),
    ("/admin/e", "E"),
];
const AFTER: [(&str, &str); 1] = [
    ("/admin/f", "F"),
];
"#;
    assert_eq!(
        closed_entries(source),
        vec![(s("/admin/c"), s("C")), (s("/admin/e"), s("E"))]
    );
}

/// The `(path, title)` entries of the array `CLOSED` in `source`, one per line as `rustfmt` writes them; commented lines are left out.
fn closed_entries(source: &str) -> Vec<(String, String)> {
    array_body(source, "CLOSED")
        .lines()
        .filter_map(|line| {
            let entry = line.trim().strip_prefix("(\"")?.strip_suffix("\"),")?;
            let (path, title) = entry.split_once("\", \"")?;
            Some((s(path), s(title)))
        })
        .collect()
}
