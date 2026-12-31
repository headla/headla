//! A list sorts by a field of the item a relation links to (issue #257): `sort=author.name` orders the articles by the name of their author,
//! not by the key of the link. The sort is read through the caller's grants like a filter on the relation: a column the role may not read
//! cannot be used to order the list.

mod common;

use common::{access_token, send};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The author names of the articles that have one, in the order the list gave them.
fn names(body: &Value) -> Vec<String> {
    body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| a["author"]["name"].as_str())
        .map(String::from)
        .collect()
}

#[tokio::test]
async fn articles_sort_by_the_name_of_their_author_and_not_by_the_key() {
    with_env(true, |env| async move {
        let s: common::Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let up = send(
            &s,
            "GET",
            "/items/articles?fields=*,author.name&sort=author.name",
            Some(&admin),
            Value::Null,
        )
        .await;
        assert_eq!(up.status, 200, "{:?}", up.body);
        let asc = names(&up.body);
        let mut sorted = asc.clone();
        sorted.sort_by_key(|n| n.to_lowercase());
        assert!(asc.len() >= 3 && asc == sorted, "{asc:?}");
        let down = send(
            &s,
            "GET",
            "/items/articles?fields=*,author.name&sort=-author.name",
            Some(&admin),
            Value::Null,
        )
        .await;
        let desc = names(&down.body);
        let mut reversed = sorted.clone();
        reversed.reverse();
        assert_eq!(desc, reversed, "{desc:?}");
        for bad in ["author.nope", "title.name", "nope.name", "author.name.x"] {
            let a = send(
                &s,
                "GET",
                &format!("/items/articles?sort={bad}"),
                Some(&admin),
                Value::Null,
            )
            .await;
            assert_eq!(
                (a.status, a.body["code"].clone()),
                (400, json!("INVALID_QUERY_PARAMETER")),
                "{bad}: {:?}",
                a.body
            );
        }
    })
    .await;
}

#[tokio::test]
async fn a_column_the_role_may_not_read_cannot_order_the_list() {
    with_env(true, |env| async move {
        let s: common::Services = Arc::new(env.offline_services());
        let open = send(
            &s,
            "GET",
            "/items/articles?sort=author.name",
            None,
            Value::Null,
        )
        .await;
        assert_eq!(open.status, 200, "{:?}", open.body);
        let hidden = send(
            &s,
            "GET",
            "/items/articles?sort=author.email",
            None,
            Value::Null,
        )
        .await;
        assert_eq!(hidden.status, 400, "{:?}", hidden.body);
    })
    .await;
}
