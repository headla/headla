//! The edges of an export found in its review (issue #525): a field of several related items, a singleton, and an item whose
//! key is `export`. A module of `items_export.rs` (the closest tests, which set up the same requests) because that file would
//! pass 300 lines with them.

use super::get_text;
use crate::common::api::{collections, ok};
use crate::common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The lines of a CSV answer.
fn lines(text: &str) -> Vec<&str> {
    text.split_terminator("\r\n").collect()
}

#[tokio::test]
async fn a_field_of_several_related_items_is_one_cell_of_their_values() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        collections(&s, &admin, &[("posts", "title"), ("tags", "name")]).await;
        let tags =
            json!({"kind": "m2m", "collection": "posts", "related": "tags", "alias": "tags"});
        ok(&s, "POST", "/relations", &admin, tags).await;
        let body = json!({"title": "Hello", "tags": [{"name": "news"}, {"name": "rust"}]});
        ok(&s, "POST", "/items/posts", &admin, body).await;
        let (status, _, _, text) =
            get_text(&s, Some(&admin), "/export/posts?fields=title,tags.name").await;
        assert_eq!(status, 200, "{text}");
        assert_eq!(lines(&text), ["title,tags.name", "Hello,\"news, rust\""]);
    })
    .await;
}

#[tokio::test]
async fn a_singleton_is_exported_as_its_one_item() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let read = ok(&s, "GET", "/items/site_settings", &admin, Value::Null).await;
        if read.is_null() {
            let one = json!({"site_name": "My Site"});
            ok(&s, "POST", "/items/site_settings", &admin, one).await;
        }
        let (status, _, _, text) =
            get_text(&s, Some(&admin), "/export/site_settings?fields=site_name").await;
        assert_eq!(status, 200, "{text}");
        assert_eq!(lines(&text).len(), 2, "the header and the one item: {text}");
        assert_eq!(lines(&text)[0], "site_name");
        assert!(!lines(&text)[1].is_empty(), "{text}");
    })
    .await;
}

#[tokio::test]
async fn the_export_path_never_hides_an_item_whose_key_is_export() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        // `/items/{collection}/{id}` reads an item for every key: `export` is a key like any other, never a file.
        let (status, kind, _, text) = get_text(&s, Some(&admin), "/items/articles/export").await;
        assert!(!kind.starts_with("text/csv"), "{status} {kind}: {text}");
        let (status, kind, _, _) = get_text(&s, Some(&admin), "/export/articles").await;
        assert_eq!((status, kind.as_str()), (200, "text/csv; charset=utf-8"));
    })
    .await;
}

/// Issue #1010: every `next` of a list sorted by text too long for a cursor is one the server accepts, and the export of that list is
/// whole. The closest test is `a_list_read_by_cursor_says_where_its_next_page_starts` in `items_export.rs`; it cannot be extended,
/// because it reads two pages of numbers with an estimate, and the long bodies would change what its other requests carry.
#[tokio::test]
async fn a_list_sorted_by_long_text_pages_and_exports_to_its_end() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        for id in 1..=6 {
            let letter = if id % 2 == 0 { "x" } else { "\u{e9}" };
            let body = json!({"body": format!("{}{id}", letter.repeat(3_000))});
            ok(&s, "PATCH", &format!("/items/articles/{id}"), &admin, body).await;
        }
        let list = "/items/articles?fields=id&sort=body&limit=2&count=all&after=";
        let (mut after, mut ids, mut all) = ("start".to_string(), vec![], 0);
        for _ in 0..4 {
            let page = send(
                &s,
                "GET",
                &format!("{list}{after}"),
                Some(&admin),
                Value::Null,
            )
            .await;
            assert_eq!(page.status, 200, "{:?}", page.body);
            all = page.body["count"]["all"].as_u64().unwrap_or(0) as usize;
            let rows = page.body["data"].as_array().cloned().unwrap_or_default();
            ids.extend(rows.iter().map(|r| r["id"].to_string()));
            after = page.body["next"].as_str().unwrap_or_default().to_string();
        }
        assert_eq!(after, "", "the last page has no next");
        let uri = "/export/articles?fields=id&sort=body";
        let (status, _, _, text) = get_text(&s, Some(&admin), uri).await;
        assert_eq!((status, ids.len()), (200, all));
        assert_eq!(lines(&text)[1..], ids, "the export is the list, whole");
        // `["xx…",1]` as hexadecimal digits, longer than any cursor the server makes.
        let forged = format!("5b22{}222c315d", "78".repeat(2_045));
        let refused = send(
            &s,
            "GET",
            &format!("{list}{forged}"),
            Some(&admin),
            Value::Null,
        )
        .await;
        assert_eq!(refused.status, 400, "{:?}", refused.body);
    })
    .await;
}
