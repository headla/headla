//! The writes Headla makes for a relation field set a column of another collection that the request did not name: a refusal of such a write
//! does not name a column that is hidden from the caller either (issue #1377).
//!
//! Closest existing test: `a_wrong_key_says_nothing_of_a_collection_or_field_the_caller_may_not_write` in `related_key_tests.rs`, about a
//! column the request names. It cannot be extended: that file is at the size limit.

use crate::items::relation_world::{open, world};
use crate::testing::grant;
use headla_core::*;
use serde_json::{json, Value};

/// The refusal of a new post with `links`, when the public may use `privilege` on `coll` for the column `only`, and may read `coll` or not.
async fn refused(
    links: &Value,
    (coll, privilege, only): (&str, &str, &str),
    reads: bool,
) -> Option<ApiError> {
    let mut grants = open("insert", &["posts"]);
    grants.extend(open("select", &["posts", "tags"]));
    if reads {
        grants.extend(open("select", &[coll]));
    }
    let mut limited = grant(ANON_ROLE, coll, privilege, "allow");
    limited.columns = Some(vec![only.into()]);
    grants.push(limited);
    let (s, _) = world(grants).await;
    let made = s.items.create("posts", links, &Caller::anon()).await;
    made.err()
}

#[tokio::test]
async fn a_link_that_is_refused_names_its_column_only_to_who_may_read_it() {
    for (links, on, column) in [
        (
            json!({"title": "T", "comments": [{"text": "x"}]}),
            ("comments", "insert", "text"),
            "post",
        ),
        (
            json!({"title": "T", "comments": [1]}),
            ("comments", "update", "text"),
            "post",
        ),
        (
            json!({"title": "T", "tags": [1]}),
            ("posts_tags", "insert", "posts_id"),
            "tags_id",
        ),
    ] {
        let why = headla_access::column_forbidden(column, on.0);
        let hidden = ApiError::unseen::<()>(ApiError::Forbidden, why.to_string()).err();
        assert_eq!(refused(&links, on, false).await, hidden, "{links}");
        assert_eq!(refused(&links, on, true).await, Some(why), "{links}");
    }
}
