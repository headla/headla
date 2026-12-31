//! The requests of the large suite (issue #525) on two million posts: the first page of a filtered and sorted list, the exact and
//! the estimated count, a deep page by cursor and the same depth by page number (for comparison), and what the admin's content
//! list asks for. Each request number gives another request (another bound, page or cursor), so the cache answers few of them.

use super::super::scenarios::{Call, Scenario};
use headla::libs::core::Cursor;
use serde_json::json;

/// The filter of the lists: published posts with at most `views` views (an index on `status` and `views` answers it).
fn filter(views: u64) -> String {
    json!({"status": {"_eq": "published"}, "views": {"_lte": views}}).to_string()
}

fn get(path: String) -> Call {
    ("GET", path, None)
}

/// The first page of the list, its filter bound moved with the request number.
fn first_page(i: u64) -> Call {
    let f = filter(99_999 - i % 5_000);
    get(format!(
        "/items/bench_posts?filter={f}&sort=-views&limit=25&fields=id,title,status,views"
    ))
}

/// The counts of the list: exact (`all`, `matching`) or estimated.
fn counted(kind: &'static str) -> impl Fn(u64) -> Call {
    move |i| {
        let f = filter(99_999 - i % 1_000);
        get(format!(
            "/items/bench_posts?filter={f}&limit=0&count={kind}"
        ))
    }
}

/// A page half way down the list by cursor: after the posts with more than `views` views.
fn deep_by_cursor(i: u64) -> Call {
    let after = Cursor::encode(&[json!(50_000 - i % 1_000), json!(0)]);
    get(format!("/items/bench_posts?filter={}&sort=-views&limit=25&fields=id,title,status,views&after={after}", filter(99_999)))
}

/// The same depth by page number: PostgreSQL reads and drops every row before it (`OFFSET`).
fn deep_by_page(i: u64) -> Call {
    let page = 26_000 + i % 1_000;
    get(format!("/items/bench_posts?filter={}&sort=-views&limit=25&fields=id,title,status,views&page={page}", filter(99_999)))
}

/// What the admin's content list asks for (`admin/src/features/items/api.rs`, `query`): a page of every field and, with no search
/// or filter, the one count.
fn admin_list(i: u64) -> Call {
    let page = 1 + i % 2_000;
    get(format!("/items/bench_posts?fields=id,title,status,views,body,author&limit=25&page={page}&count=matching"))
}

fn scenario(name: &'static str, make: impl Fn(u64) -> Call + Send + Sync + 'static) -> Scenario {
    Scenario {
        name,
        make: Box::new(make),
    }
}

/// The scenarios, in the order they run.
pub fn all() -> Vec<Scenario> {
    vec![
        scenario("large_list", first_page),
        scenario("large_count", counted("all,matching")),
        scenario("large_estimate", counted("estimate")),
        scenario("large_deep", deep_by_cursor),
        scenario("large_deep_offset", deep_by_page),
        scenario("large_admin_list", admin_list),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_suite_measures_what_the_issue_lists_and_varies_every_request() {
        let all = all();
        let names: Vec<&str> = all.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "large_list",
                "large_count",
                "large_estimate",
                "large_deep",
                "large_deep_offset",
                "large_admin_list"
            ]
        );
        for s in &all {
            let distinct: BTreeSet<String> = (0..1_000).map(|i| (s.make)(i).1).collect();
            assert_eq!(
                distinct.len(),
                1_000,
                "{}: a thousand requests, a thousand lists",
                s.name
            );
        }
    }

    #[test]
    fn the_counts_ask_for_the_exact_and_the_estimated_count_and_no_rows() {
        let (_, exact, _) = counted("all,matching")(3);
        let (_, estimate, _) = counted("estimate")(3);
        assert!(
            exact.contains("count=all,matching") && exact.contains("limit=0"),
            "{exact}"
        );
        assert!(estimate.contains("count=estimate"), "{estimate}");
    }

    #[test]
    fn the_deep_page_by_cursor_starts_half_way_and_the_one_by_page_as_deep() {
        let (_, path, _) = deep_by_cursor(7);
        let after = path.rsplit("after=").next().unwrap_or_default();
        assert_eq!(
            Cursor::parse(after).ok(),
            Some(Cursor::From(vec![json!(49_993), json!(0)]))
        );
        let (_, by_page, _) = deep_by_page(0);
        assert!(by_page.ends_with("&page=26000"), "{by_page}");
    }
}
