//! `GET /items/{collection}/{id}?rights=update,delete` through the API router of this crate (issue #555): each asked right lands in
//! its own field of the answer.
//!
//! The closest tests are `the_read_of_one_item_says_whether_the_row_policies_let_the_caller_change_it` (`crates/server/tests/item_rights.rs`),
//! which asks the same route through the whole app, and `the_demo_author_reads_what_they_may_do` (`abilities.rs`), which signs the
//! author in through this router. The first cannot be extended: the merge gate's mutation run (#521) runs only the tests of the crate it
//! changes. The second keeps the author's token inside its helper and checks another route, so the item read would not fit there.

mod common;

use common::call;
use headla_testkit::http::request;
use headla_testkit::{with_env, AUTHOR_PW};
use serde_json::{json, Value};

#[tokio::test]
async fn the_update_and_delete_rights_land_in_their_own_fields() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let login = json!({"email": "author@example.com", "password": AUTHOR_PW}).to_string();
        let (st, v) = call(&app, request("POST", "/auth/login", None, &login)).await;
        assert_eq!(st, 200, "the author signs in: {v}");
        let token = v["data"]["access_token"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        // Article 1 is the author's own: the row policies let them change it, and their role has no delete grant.
        let path = "/items/articles/1?rights=update,delete";
        let (st, v) = call(&app, request("GET", path, Some(&token), "")).await;
        assert_eq!(st, 200, "{v}");
        assert_eq!(v["rights"], json!({"update": true, "delete": false}));
        let (_, v) = call(&app, request("GET", "/items/articles/1", Some(&token), "")).await;
        assert_eq!(
            v.get("rights"),
            None::<&Value>,
            "only asked rights are answered"
        );
    })
    .await;
}
