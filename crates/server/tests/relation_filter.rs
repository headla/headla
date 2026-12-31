//! A filter that reaches through a relation (`filter[author][email]`) is read through the caller's grants like any other column (issue #257): a role that
//! may not read a column of the related collection cannot use it to find out what the values are.

mod common;

use common::{access_token, send};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::Value;
use std::sync::Arc;

#[tokio::test]
async fn a_filter_through_a_relation_needs_the_column_of_the_related_item() {
    with_env(true, |env| async move {
        let s: common::Services = Arc::new(env.offline_services());
        let hidden = "/items/articles?filter[author][email][_eq]=nobody@example.com&fields=id";
        let open = "/items/articles?filter[author][name][_eq]=nobody&fields=id";
        let a = send(&s, "GET", hidden, None, Value::Null).await;
        // As a column that does not exist (issue #1377; a 403 until then).
        assert_eq!(a.status, 400, "{:?}", a.body);
        let b = send(&s, "GET", open, None, Value::Null).await;
        assert_eq!(b.status, 200, "{:?}", b.body);
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let c = send(&s, "GET", hidden, Some(&admin), Value::Null).await;
        assert_eq!(c.status, 200, "{:?}", c.body);
        // The same column, inside `_and` (a filter written as JSON).
        let nested = "/items/articles?fields=id&filter=%7B%22_and%22%3A%5B%7B%22author%22%3A%7B%22email%22%3A%7B%22_eq%22%3A%22x%22%7D%7D%7D%5D%7D";
        let d = send(&s, "GET", nested, None, Value::Null).await;
        assert_eq!(d.status, 400, "{:?}", d.body);
    })
    .await;
}
