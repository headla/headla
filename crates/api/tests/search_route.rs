//! `GET /search` through the API router of this crate (issue #29): the project-wide search is served at its path and reads its
//! query there.
//!
//! The closest test is `the_project_wide_search_answers_the_hits_of_each_collection_and_refuses_a_wrong_limit`
//! (`crates/server/tests/search_http.rs`), which asks the same route through the whole app. It cannot be extended: the merge
//! gate's mutation run (#521) runs only the tests of the crate it changes, so a test in `headla-server` never sees a mutant of
//! the routes of `headla-api` (`search::routes`, `search::handlers::routes`).

mod common;

use headla_testkit::{with_env, ADMIN_PW};

#[tokio::test]
async fn the_project_wide_search_is_served_at_its_path_and_reads_its_limit() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let (st, v) = common::send(&app, "GET", "/search?search=a&limit=3", Some(&admin), "").await;
        assert_eq!(st, 200, "the search answers at /search: {v}");
        assert!(v["data"].is_array(), "the groups of hits: {v}");
        let (st, v) =
            common::send(&app, "GET", "/search?search=a&limit=21", Some(&admin), "").await;
        assert_eq!(
            st, 400,
            "a limit above 20 is refused by the search itself: {v}"
        );
    })
    .await;
}

/// Issue #292: a search without `locale` is read in the language the signed-in person chose on every route that reads the items query, not
/// only on the items and files lists. The `/probe` route stands for each of them (the users, roles, activity, jobs and versions lists): it
/// takes the caller and the query the way they do and answers the locale the query carries. A new test beside the one above, which it
/// cannot extend: that one asks `/search`, which reads its own query, not the items query.
#[tokio::test]
async fn a_search_without_locale_is_read_in_the_chosen_language_on_every_items_query_route() {
    use axum::routing::get;
    use headla_api::http::extract::{Auth, ExportQuery, ItemQuery};
    with_env(true, |env| async move {
        // Issue #525: the export (`/probe-export`) reads the same query and the same language as the list the caller sees.
        let probe = axum::Router::new()
            .route(
                "/probe",
                get(|Auth(_): Auth, ItemQuery(q): ItemQuery| async move {
                    axum::Json(serde_json::json!({ "locale": q.locale }))
                }),
            )
            .route(
                "/probe-export",
                get(|Auth(_): Auth, ExportQuery(q): ExportQuery| async move {
                    axum::Json(serde_json::json!({ "locale": q.locale }))
                }),
            );
        let app = common::app_with(&env, probe);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let chosen = r#"{"language": "en-US"}"#;
        let (st, v) =
            common::send(&app, "PATCH", "/users/me/preferences", Some(&admin), chosen).await;
        assert_eq!(st, 200, "the admin chooses en-US: {v}");
        let locale = |path: &'static str, token: Option<String>| {
            let app = app.clone();
            async move {
                let req = headla_testkit::http::request("GET", path, token.as_deref(), "");
                let resp = tower::ServiceExt::oneshot(app, req).await.unwrap();
                headla_testkit::http::answer(resp).await.2["locale"].clone()
            }
        };
        let me = Some(admin.clone());
        for probe in ["/probe", "/probe-export"] {
            let chosen = format!("{probe}?search=11%2F29%2F2026");
            let named = format!("{probe}?search=x&locale=de");
            let (chosen, named) = (chosen.leak() as &str, named.leak() as &str);
            assert_eq!(
                locale(chosen, me.clone()).await,
                "en-US",
                "{probe}: no locale: the chosen language"
            );
            assert_eq!(
                locale(named, me.clone()).await,
                "de",
                "{probe}: the locale the request names wins"
            );
        }
        assert_eq!(
            locale("/probe?sort=id", me).await,
            serde_json::Value::Null,
            "no search: no language is looked up"
        );
        assert_eq!(
            locale("/probe?search=x", None).await,
            serde_json::Value::Null,
            "no person: no language"
        );
    })
    .await;
}
