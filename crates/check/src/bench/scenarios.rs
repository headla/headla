//! What the load asks of the API: the six requests of the suite (list with filter and sort, read one, deep read with two relation
//! levels, create, update, search) on the seeded data. Reads vary the page, the id or the word with the request number, so most of
//! them miss the cache and reach PostgreSQL.

use serde_json::{json, Value};

/// One request: method, path with query, body.
pub type Call = (&'static str, String, Option<Value>);

/// A scenario: a name and how request number `i` looks.
pub struct Scenario {
    pub name: &'static str,
    pub make: Box<dyn Fn(u64) -> Call + Send + Sync>,
}

/// The size of the seeded data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Data {
    pub posts: u64,
    pub authors: u64,
}

/// An id of the first `n` that request `i` reads: spread over all of them, not the same few.
fn spread(i: u64, n: u64) -> u64 {
    1 + i.wrapping_mul(7919) % n.max(1)
}

/// The scenarios, in the order they run.
pub fn all(d: Data) -> Vec<Scenario> {
    let mut all = reads(d);
    all.extend(writes_and_search(d));
    all.sort_by_key(|s| {
        ["list", "read", "deep", "create", "update", "search"]
            .iter()
            .position(|n| *n == s.name)
    });
    all
}

/// The list of the suite: a filter on one field and a sort by another, a hundred pages of twenty different sizes (two thousand
/// requests that are not the same one).
fn list_call(i: u64) -> Call {
    let filter = json!({"status": {"_eq": "published"}});
    let (page, limit) = (1 + i % 100, 20 + (i / 100) % 20);
    ("GET", format!("/items/bench_posts?filter={filter}&sort=-views&limit={limit}&page={page}&fields=id,title,status,views"), None)
}

/// The same list before the collection has an index (issue #222): PostgreSQL reads and sorts the whole table for each request. The
/// suite runs it first, then makes the index on `status` and `views`, then runs `list` again.
pub fn scan() -> Scenario {
    Scenario {
        name: "list_scan",
        make: Box::new(list_call),
    }
}

/// The reads of one list, one item and one item with its relations.
fn reads(d: Data) -> Vec<Scenario> {
    vec![
        Scenario {
            name: "list",
            make: Box::new(list_call),
        },
        Scenario {
            name: "read",
            make: Box::new(move |i| {
                (
                    "GET",
                    format!("/items/bench_posts/{}", spread(i, d.posts)),
                    None,
                )
            }),
        },
        Scenario {
            name: "deep",
            make: Box::new(move |i| {
                let id = spread(i, d.posts);
                (
                    "GET",
                    format!("/items/bench_posts/{id}?fields=title,author.name,author.team.name"),
                    None,
                )
            }),
        },
    ]
}

/// Create, update and search.
fn writes_and_search(d: Data) -> Vec<Scenario> {
    vec![
        Scenario {
            name: "create",
            make: Box::new(move |i| {
                let body = json!({"title": format!("Created {i}"), "status": "draft", "views": 0, "body": "made by the benchmark",
                                  "author": 1 + i % d.authors.max(1)});
                ("POST", "/items/bench_posts".to_string(), Some(body))
            }),
        },
        Scenario {
            name: "update",
            make: Box::new(move |i| {
                let id = spread(i, d.posts);
                (
                    "PATCH",
                    format!("/items/bench_posts/{id}"),
                    Some(json!({"views": i % 100_000})),
                )
            }),
        },
        Scenario {
            name: "search",
            make: Box::new(move |i| {
                let (word, page) = (format!("topic{}", i % 400), 1 + (i / 400) % 10);
                (
                    "GET",
                    format!(
                        "/items/bench_posts?search={word}&limit=25&page={page}&fields=id,title"
                    ),
                    None,
                )
            }),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: Data = Data {
        posts: 1000,
        authors: 50,
    };

    #[test]
    fn the_suite_has_the_six_requests_of_the_issue_in_order() {
        let names: Vec<&str> = all(DATA).iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            ["list", "read", "deep", "create", "update", "search"]
        );
    }

    #[test]
    fn the_scan_asks_for_the_same_lists_as_the_list_that_comes_after_the_index() {
        let (scan, list) = (scan(), &all(DATA)[0]);
        assert_eq!((scan.name, list.name), ("list_scan", "list"));
        for i in [0, 7, 1234] {
            assert_eq!((scan.make)(i), (list.make)(i));
        }
        let (_, path, _) = (scan.make)(3);
        assert!(
            path.contains("sort=-views") && path.contains("status"),
            "{path}"
        );
    }

    #[test]
    fn a_read_stays_inside_the_data_and_does_not_ask_for_the_same_item_twice_in_a_row() {
        let reads = &all(DATA)[1];
        let ids: Vec<u64> = (0..2000)
            .map(|i| {
                let (method, path, body) = (reads.make)(i);
                assert_eq!((method, body), ("GET", None));
                path.rsplit('/')
                    .next()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(0)
            })
            .collect();
        assert!(ids.iter().all(|id| (1..=1000).contains(id)));
        let distinct: std::collections::BTreeSet<_> = ids.iter().collect();
        assert!(distinct.len() > 500, "{} distinct ids", distinct.len());
    }

    #[test]
    fn the_deep_read_goes_two_levels_and_a_list_pages_through_the_data() {
        let all = all(DATA);
        let (_, deep, _) = (all[2].make)(5);
        assert!(deep.contains("author.team.name"), "{deep}");
        let lists: std::collections::BTreeSet<String> =
            (0..4000).map(|i| (all[0].make)(i).1).collect();
        assert_eq!(
            lists.len(),
            2000,
            "two thousand different lists, so the cache does not answer them all"
        );
        let searches: std::collections::BTreeSet<String> =
            (0..8000).map(|i| (all[5].make)(i).1).collect();
        assert_eq!(searches.len(), 4000, "four thousand different searches");
    }

    #[test]
    fn writes_send_json_that_fits_the_collection() {
        let all = all(DATA);
        let (m, path, body) = (all[3].make)(7);
        assert_eq!((m, path.as_str()), ("POST", "/items/bench_posts"));
        let body = body.unwrap_or_default();
        assert_eq!(body["title"], "Created 7");
        assert!(body["author"]
            .as_u64()
            .is_some_and(|a| (1..=50).contains(&a)));
        let (m, path, body) = (all[4].make)(7);
        assert_eq!(m, "PATCH");
        assert!(path.starts_with("/items/bench_posts/"));
        assert!(body.is_some_and(|b| b["views"].is_u64()));
    }
}
