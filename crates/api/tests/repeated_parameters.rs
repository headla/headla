//! Issue #1520 through the API router of this crate: a query parameter with one value that is given twice is refused on every route,
//! before the route reads it, and a repeated list still adds up.
//!
//! The closest tests are `only_a_list_read_by_cursor_answers_its_next_cursor` (`items_after_export.rs`) and
//! `the_project_wide_search_is_served_at_its_path_and_reads_its_limit` (`search_route.rs`). They cannot be extended: each asks what one
//! route answers, and this rule belongs to none of them.

mod common;

use headla_testkit::with_env;
use serde_json::json;

/// Requests with one parameter given twice, and the parameter the refusal names.
const TWICE: [(&str, &str, &str); 22] = [
    ("GET", "/items/articles?limit=1&limit=2", "limit"),
    ("GET", "/items/articles?limit=2&sort=id&limit=2", "limit"),
    ("GET", "/items/articles?offset=1&offset=2", "offset"),
    ("GET", "/items/articles?page=1&page=2", "page"),
    ("GET", "/items/articles?after=start&after=start", "after"),
    ("GET", "/items/articles?search=a&search=b", "search"),
    (
        "GET",
        "/items/articles?search=a&locale=de&locale=en",
        "locale",
    ),
    (
        "GET",
        "/items/articles?filter=%7B%7D&filter=%7B%7D",
        "filter",
    ),
    (
        "GET",
        "/items/articles?filter[slug][_eq]=a&filter%5Bslug%5D%5B_eq%5D=b",
        "filter[slug][_eq]",
    ),
    ("GET", "/items/articles/1?locale=de&locale=en", "locale"),
    ("GET", "/files?limit=1&limit=2", "limit"),
    ("GET", "/assets/1?width=10&width=20", "width"),
    ("GET", "/activity?user=a&user=b", "user"),
    ("GET", "/activity?limit=1&limit=2", "limit"),
    ("GET", "/jobs?state=failed&state=done", "state"),
    ("GET", "/search?search=a&search=b", "search"),
    ("GET", "/search?search=a&limit=1&limit=2", "limit"),
    ("GET", "/export/articles?format=csv&format=csv", "format"),
    // An export reads no page, but two of them are still two values of one parameter.
    ("GET", "/export/articles?limit=1&limit=2", "limit"),
    ("GET", "/files/export?format=csv&format=csv", "format"),
    // These two read their query with the extractor of the web framework.
    ("DELETE", "/auth/sessions?return=count&return=x", "return"),
    (
        "DELETE",
        "/collections/articles?preview=true&preview=false",
        "preview",
    ),
];

#[tokio::test]
async fn a_single_parameter_given_twice_is_refused_on_every_route() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        for (method, uri, name) in TWICE {
            let (st, v) = common::send(&app, method, uri, Some(&admin), "").await;
            assert_eq!(st, 400, "{method} {uri}: {v}");
            assert_eq!(v["code"], "INVALID_QUERY_PARAMETER", "{uri}: {v}");
            let said = format!("\"{name}\" may be given only once.");
            assert_eq!(v["detail"], said, "{uri}");
        }
    })
    .await;
}

#[tokio::test]
async fn repeated_lists_still_add_up() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let get = |uri: &'static str| {
            let (app, admin) = (app.clone(), admin.clone());
            async move {
                let (st, v) = common::send(&app, "GET", uri, Some(&admin), "").await;
                assert_eq!(st, 200, "{uri}: {v}");
                v
            }
        };
        let one = get("/items/articles?sort=status,-views&fields=status,views&count=all,matching");
        let two = get("/items/articles?sort=status&sort=-views&fields=status&fields=views&count=all&count=matching");
        let (one, two) = (one.await, two.await);
        assert_eq!(two, one, "two lists are one longer list");
        assert_eq!(two["count"], json!({"all": 6, "matching": 6}));
        let sums = get("/items/articles?aggregate[sum]=views&aggregate[sum]=id").await;
        let row = &sums["data"][0]["sum"];
        assert!(row["views"].is_number() && row["id"].is_number(), "{sums}");
        // Both forms of a filter have to match: no article is a draft and published.
        let both = get(
            "/items/articles?filter=%7B%22status%22:%7B%22_eq%22:%22draft%22%7D%7D&filter[status][_eq]=published",
        );
        assert_eq!(both.await["data"], json!([]));
    })
    .await;
}

/// Requests with a key given twice in one object of a JSON parameter, and what the refusal says first.
const KEY_TWICE: [(&str, &str); 3] = [
    (
        "/items/articles?filter=%7B%22slug%22:%7B%22_eq%22:%22a%22,%22_eq%22:%22b%22%7D%7D",
        "\"filter\" has the key \"_eq\" more than once in one object",
    ),
    (
        "/export/articles?format=csv&filter=%7B%22id%22:%7B%22_eq%22:1%7D,%22id%22:%7B%22_eq%22:2%7D%7D",
        "\"filter\" has the key \"id\" more than once in one object",
    ),
    (
        "/items/articles?aggregate=%7B%22countDistinct%22:%22id%22,%22countDistinct%22:%22slug%22%7D",
        "\"aggregate\" has the key \"countDistinct\" more than once in one object",
    ),
];

/// Requests whose body, read as free JSON, has a key twice in one object, and that key (issue #1608).
const BODY_KEY_TWICE: [(&str, &str, &str, &str); 5] = [
    (
        "POST",
        "/items/articles",
        r#"{"title":"a","slug":"twice-1","slug":"twice-2"}"#,
        "slug",
    ),
    (
        "POST",
        "/items/articles",
        r#"[{"title":"a"},{"title":"b","title":"c"}]"#,
        "title",
    ),
    (
        "PATCH",
        "/items/articles/1",
        r#"{"slug":"twice-1","slug":"twice-2"}"#,
        "slug",
    ),
    (
        "PATCH",
        "/settings",
        r#"{"project_name":"a","project_name":"b"}"#,
        "project_name",
    ),
    (
        "PATCH",
        "/fields/articles/title",
        r#"{"options":{"placeholder":"a","placeholder":"b"}}"#,
        "placeholder",
    ),
];

async fn key_twice_is_refused(app: &axum::Router, admin: &str, when: &str) {
    for (method, uri, body, key) in BODY_KEY_TWICE {
        let (st, v) = common::send(app, method, uri, Some(admin), body).await;
        assert_eq!(st, 400, "{when}, {method} {uri}: {v}");
        assert_eq!(v["code"], "INVALID_BODY", "{when}, {method} {uri}: {v}");
        let said = format!("The body has the key \"{key}\" more than once in one object");
        let detail = v["detail"].as_str().unwrap_or_default();
        assert!(detail.starts_with(&said), "{when}, {method} {uri}: {v}");
    }
    for (uri, said) in KEY_TWICE {
        let (st, v) = common::send(app, "GET", uri, Some(admin), "").await;
        assert_eq!(st, 400, "{when}, {uri}: {v}");
        assert_eq!(v["code"], "INVALID_QUERY_PARAMETER", "{when}, {uri}: {v}");
        let detail = v["detail"].as_str().unwrap_or_default();
        assert!(detail.starts_with(said), "{when}, {uri}: {v}");
    }
}

/// Issues #1582 and #1608: the same rule inside the JSON of one parameter and of a body, also when the request names an old key that still works, because such a
/// request is written anew before the route reads it. The closest test, `a_single_parameter_given_twice_is_refused_on_every_route`,
/// cannot be extended: its table holds parameters that come twice, all refused with one sentence.
#[tokio::test]
async fn a_key_given_twice_in_the_json_of_a_parameter_or_a_body_is_refused() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        key_twice_is_refused(&app, &admin, "with the present keys").await;
        // `{"_or":[{"status":{"_eq":"draft"}},{"status":{"_eq":"published"}}]}`: one key in two objects.
        let either = "/items/articles?filter=%7B%22_or%22:[%7B%22status%22:%7B%22_eq%22:%22draft%22%7D%7D,%7B%22status%22:%7B%22_eq%22:%22published%22%7D%7D]%7D";
        let (st, v) = common::send(&app, "GET", either, Some(&admin), "").await;
        assert_eq!(st, 200, "{v}");
        assert!(v["data"].as_array().is_some_and(|rows| !rows.is_empty()), "{v}");
        let two = r#"[{"title":"One","slug":"one-1608"},{"title":"Two","slug":"two-1608"}]"#;
        let (st, v) = common::send(&app, "POST", "/items/articles", Some(&admin), two).await;
        assert_eq!(st, 200, "one key in two items: {v}");

        let rename = json!({"to": "permalink", "alias_days": 7}).to_string();
        let (st, v) = common::send(&app, "POST", "/fields/articles/slug/rename", Some(&admin), &rename).await;
        assert_eq!(st, 200, "{v}");
        let old = "/items/articles?filter=%7B%22slug%22:%7B%22_eq%22:%22a%22%7D%7D";
        let (st, v) = common::send(&app, "GET", old, Some(&admin), "").await;
        assert_eq!(st, 200, "the old key works: {v}");
        key_twice_is_refused(&app, &admin, "with an old key").await;
        // The old and the new key of a field are one key, as they are in the bracket form.
        let both = "/items/articles?filter=%7B%22slug%22:%7B%22_eq%22:%22a%22%7D,%22permalink%22:%7B%22_eq%22:%22b%22%7D%7D";
        let (st, v) = common::send(&app, "GET", both, Some(&admin), "").await;
        assert_eq!(st, 400, "{v}");
        assert_eq!(v["code"], "INVALID_QUERY_PARAMETER", "{v}");
    })
    .await;
}
