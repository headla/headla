//! Issue #525 through the API router of this crate: a list read by cursor says where its next page starts (`next`) and a list
//! read by page does not, and the export is served at `/export/{collection}` and reads its `format`.
//!
//! The closest tests are `a_list_read_by_cursor_says_where_its_next_page_starts` and
//! `an_export_is_a_csv_of_what_the_filter_finds_as_the_caller_may_read_it` (`crates/server/tests/items_export.rs`), which ask the
//! same routes through the whole app. They cannot be extended: the merge gate's mutation run (#521) runs only the tests of the
//! crate it changes, so a test in `headla-server` never sees a mutant of `headla-api` (`items::export`, `items::handlers::list`).

mod common;

use headla_testkit::http::{answer_bytes, request};
use headla_testkit::{with_env, ADMIN_PW};
use tower::ServiceExt;

#[tokio::test]
async fn only_a_list_read_by_cursor_answers_its_next_cursor() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let by_cursor = "/items/articles?fields=id&sort=id&limit=2&after=start";
        let (st, v) = common::send(&app, "GET", by_cursor, Some(&admin), "").await;
        assert_eq!(st, 200, "{v}");
        assert!(
            v["next"].is_string(),
            "a full page by cursor has a next: {v}"
        );
        assert!(
            v.get("count").is_none(),
            "no count asked, none answered: {v}"
        );
        let counted = format!("{by_cursor}&count=all");
        let (st, v) = common::send(&app, "GET", &counted, Some(&admin), "").await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(
            v["count"]["all"], 6,
            "a count asked is answered beside the cursor: {v}"
        );
        let (st, v) = common::send(&app, "GET", "/items/articles?limit=2", Some(&admin), "").await;
        assert_eq!(st, 200, "{v}");
        assert!(
            v.get("next").is_none(),
            "a list read by page has no next: {v}"
        );
    })
    .await;
}

#[tokio::test]
async fn the_export_is_served_at_its_path_and_reads_its_format() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let get = |uri: &'static str| {
            let (app, admin) = (app.clone(), admin.clone());
            async move {
                let resp = app
                    .oneshot(request("GET", uri, Some(&admin), ""))
                    .await
                    .unwrap();
                let (status, kind, bytes) = answer_bytes(resp).await;
                (status, kind, String::from_utf8_lossy(&bytes).into_owned())
            }
        };
        // Another parameter comes first: the format is the value of `format`, never of the first parameter. An export reads no
        // page and no count, so even bad values of those parameters are left alone.
        for uri in [
            "/export/articles?fields=id",
            "/export/articles?fields=id&format=csv",
            "/export/articles?fields=id&after=start&page=2",
            "/export/articles?fields=id&after=x&page=y&offset=z&limit=w&count=v",
        ] {
            let (status, kind, text) = get(uri).await;
            assert_eq!(
                (status, kind.as_str()),
                (200, "text/csv; charset=utf-8"),
                "{uri}: {text}"
            );
            assert_eq!(
                text.split_terminator("\r\n").next(),
                Some("id"),
                "{uri}: {text}"
            );
            assert_eq!(
                text.split_terminator("\r\n").count(),
                7,
                "{uri}: the head and 6 articles"
            );
        }
        let (status, _, text) = get("/export/articles?fields=id&format=sheet").await;
        assert_eq!(status, 400, "an unknown format is refused: {text}");
        assert!(
            text.contains("csv"),
            "the refusal names the formats: {text}"
        );
    })
    .await;
}
