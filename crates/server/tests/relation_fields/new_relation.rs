//! Relation-only properties on a NEW relation field (issue #620), for `relation_fields.rs`: every one given is either kept by
//! the relation the fields API makes or refused with a 422 that names it, and nothing is made. `foreign_key_table` and
//! `related_collection` are one property, read from `schema` and from the top of the body.
//!
//! These extend `a_save_that_is_refused_changes_nothing_and_bad_values_say_what_is_wrong` through
//! `not_applicable::relation_properties_on_a_plain_field_are_refused` (the closest test), which sets up the blog collections
//! and the 422 check; that test covers fields that are not relations, these cover a relation being made.

use super::common::{send, Services};
use super::not_applicable::refused_naming;
use super::ok;
use serde_json::{json, Value};

/// Runs the cases of issues #620, #1379 and #2033 on the `posts` collection that `blog` made.
pub async fn new_relations_keep_or_refuse_every_property(s: &Services, admin: &str) {
    a_new_relation_refuses_a_delete_rule_it_would_drop(s, admin).await;
    a_new_relation_refuses_two_targets_under_two_names(s, admin).await;
    a_new_relation_refuses_junction_properties_it_would_drop(s, admin).await;
    a_new_relation_reads_a_top_level_foreign_key_table(s, admin).await;
    an_image_field_is_made_with_its_link_to_files_in_one_request_or_not_at_all(s, admin).await;
    a_relation_that_makes_no_list_refuses_an_alias(s, admin).await;
}

/// `POST /relations` of a kind that makes no list refuses the name of one (issue #2033), in the preview too, and makes nothing. Closest
/// test: `a_new_relation_refuses_junction_properties_it_would_drop`; it sends to the fields API, which has no alias.
async fn a_relation_that_makes_no_list_refuses_an_alias(s: &Services, admin: &str) {
    let model = ["/relations", "/fields/posts", "/fields/tags"];
    let mut before = vec![];
    for uri in model {
        before.push(ok(s, "GET", uri, admin, Value::Null).await);
    }
    let mut body = json!({"kind": "m2o", "collection": "posts", "related": "tags", "field": "main_tag", "alias": "main_posts"});
    for uri in ["/relations", "/relations?preview=true"] {
        let a = send(s, "POST", uri, Some(admin), body.clone()).await;
        refused_naming("alias", &a.body, a.status);
    }
    for (uri, was) in model.into_iter().zip(before) {
        assert_eq!(ok(s, "GET", uri, admin, Value::Null).await, was, "{uri}");
    }
    // Null is the same as leaving it out.
    body["alias"] = Value::Null;
    ok(s, "POST", "/relations", admin, body).await;
}

/// Sends `body` to make the field `topic` on posts, expects a 422 naming `property`, and checks no field was made.
async fn refused_and_not_made(s: &Services, admin: &str, body: Value, property: &str) {
    let a = send(s, "POST", "/fields/posts", Some(admin), body.clone()).await;
    refused_naming(property, &a.body, a.status);
    let gone = send(s, "GET", "/fields/posts/topic", Some(admin), Value::Null).await;
    assert_eq!(gone.status, 403, "{body}: nothing is made");
}

/// A delete rule the new relation would not keep is refused; on main it was dropped and the relation was SET NULL.
async fn a_new_relation_refuses_a_delete_rule_it_would_drop(s: &Services, admin: &str) {
    let body = json!({"field": "topic", "type": "m2o", "schema": {"foreign_key_table": "tags", "on_delete": "CASCADE"}});
    refused_and_not_made(s, admin, body, "on_delete").await;
}

/// Two targets under the two names of one property are refused; on main the relation pointed at `tags` and `posts` was dropped.
async fn a_new_relation_refuses_two_targets_under_two_names(s: &Services, admin: &str) {
    for body in [
        json!({"field": "topic", "type": "m2o", "schema": {"foreign_key_table": "tags"}, "related_collection": "posts"}),
        json!({"field": "topic", "type": "m2o", "schema": {"related_collection": "tags"}, "foreign_key_table": "posts"}),
    ] {
        refused_and_not_made(s, admin, body, "foreign_key_table").await;
    }
}

/// Junction properties an m2o does not keep are refused, wherever they are given.
async fn a_new_relation_refuses_junction_properties_it_would_drop(s: &Services, admin: &str) {
    for (body, property) in [
        (
            json!({"field": "topic", "type": "m2o", "schema": {"foreign_key_table": "tags", "junction_collection": "posts_tags"}}),
            "junction_collection",
        ),
        (
            json!({"field": "topic", "type": "m2o", "schema": {"foreign_key_table": "tags"}, "junction_field": "tags_id"}),
            "junction_field",
        ),
        (
            json!({"field": "topic", "type": "m2o", "schema": {"foreign_key_table": "tags"}, "related_field": "posts"}),
            "related_field",
        ),
    ] {
        refused_and_not_made(s, admin, body, property).await;
    }
}

/// A target given only at the top of the body as `foreign_key_table` is read; the values the relation keeps may be given too.
async fn a_new_relation_reads_a_top_level_foreign_key_table(s: &Services, admin: &str) {
    let body = json!({"field": "topic", "type": "m2o", "foreign_key_table": "tags", "schema": {"on_delete": "SET NULL"}});
    let made = ok(s, "POST", "/fields/posts", admin, body).await;
    assert_eq!(made["schema"]["foreign_key_table"], "tags", "{made}");
    let read = ok(s, "GET", "/fields/posts/topic", admin, Value::Null).await;
    assert_eq!(read["schema"]["foreign_key_table"], "tags", "{read}");
    assert_eq!(read["schema"]["on_delete"], "SET NULL", "{read}");
}

/// The Image kind of the field sheet (issue #1379) sends one request: an m2o with the link to `files` and the `image` control. A refused
/// body (a limit the control does not take) leaves neither the field nor the link; an accepted one makes both. Closest test:
/// `a_new_relation_reads_a_top_level_foreign_key_table` (it makes a link in one request); it makes no control, so it cannot be extended.
async fn an_image_field_is_made_with_its_link_to_files_in_one_request_or_not_at_all(
    s: &Services,
    admin: &str,
) {
    // The body the admin sends (`field_body`): an integer that holds `m2o`, with the link in `schema`.
    let sent = |table: &str, limit: u32| {
        json!({"field": "banner", "type": "integer", "schema": {"foreign_key_table": table},
               "meta": {"kind": ["m2o"], "control": "image", "control_options": {"limit": limit}}})
    };
    let body = |limit: u32| sent("files", limit);
    let a = send(s, "POST", "/fields/posts", Some(admin), body(0)).await;
    assert_eq!(a.status, 400, "{:?}", a.body);
    let gone = send(s, "GET", "/fields/posts/banner", Some(admin), Value::Null).await;
    assert_eq!(gone.status, 403, "no field after a refusal");
    let none = ok(s, "GET", "/relations", admin, Value::Null).await;
    assert!(
        !none.to_string().contains("banner"),
        "no link after a refusal: {none}"
    );
    // A collection that does not exist is refused by the service checks, before the database is asked: nothing is made.
    let refused = send(s, "POST", "/fields/posts", Some(admin), sent("nowhere", 12)).await;
    assert_eq!(refused.status, 400, "{:?}", refused.body);
    let gone = send(s, "GET", "/fields/posts/banner", Some(admin), Value::Null).await;
    assert_eq!(gone.status, 403, "no field after the service refused");
    let made = ok(s, "POST", "/fields/posts", admin, body(12)).await;
    assert_eq!(made["schema"]["foreign_key_table"], "files", "{made}");
    assert_eq!(made["meta"]["control"], "image", "{made}");
    let relations = ok(s, "GET", "/relations", admin, Value::Null).await;
    assert!(
        relations.to_string().contains("banner"),
        "the link is there too: {relations}"
    );
}

/// The database refuses the link of an Image field after the column was added (issue #1379): a trigger written with SQL makes the
/// insert of the relation row fail, which happens inside the transaction after `ADD COLUMN` and the insert of the field row. The column,
/// the field row and the relation are all gone; the same request works once the trigger is dropped.
/// Closest test: `an_image_field_is_made_with_its_link_to_files_in_one_request_or_not_at_all`; its refusals come from the service checks
/// and need no SQL, while this one needs the database (`env.db`), which the shared helper chain does not pass on, so it cannot be extended.
#[tokio::test]
async fn the_database_refusing_the_link_of_an_image_field_leaves_no_column_field_or_relation() {
    use std::sync::Arc;
    headla_testkit::with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = super::access_token(&s, "admin@example.com", headla_testkit::ADMIN_PW).await;
        super::blog(&s, &admin).await;
        let pool = &env.db.pool;
        let sql = |q: &'static str| sqlx::query(q).execute(pool);
        sql("CREATE FUNCTION refuse_banner() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'refused by the test'; END $$").await.unwrap();
        sql("CREATE TRIGGER refuse_banner BEFORE INSERT ON headla_relations FOR EACH ROW WHEN (NEW.from_field = 'banner') EXECUTE FUNCTION refuse_banner()").await.unwrap();
        let body = json!({"field": "banner", "type": "integer", "schema": {"foreign_key_table": "files"},
                          "meta": {"kind": ["m2o"], "control": "image", "control_options": {"limit": 12}}});
        let refused = send(&s, "POST", "/fields/posts", Some(&admin), body.clone()).await;
        assert!(refused.status >= 400, "{}: {:?}", refused.status, refused.body);
        let count = |q: &'static str| async move { sqlx::query_scalar::<_, i64>(q).fetch_one(pool).await.unwrap() };
        let columns = "SELECT count(*) FROM information_schema.columns WHERE table_schema = current_schema() AND table_name = 'posts' AND column_name = 'banner'";
        assert_eq!(count(columns).await, 0, "the column was rolled back");
        let rows = "SELECT count(*) FROM headla_fields WHERE collection = 'posts' AND field = 'banner'";
        assert_eq!(count(rows).await, 0, "the field row was rolled back");
        let gone = send(&s, "GET", "/fields/posts/banner", Some(&admin), Value::Null).await;
        assert_eq!(gone.status, 403, "no field is read back");
        let links = "SELECT count(*) FROM headla_relations WHERE from_collection = 'posts' AND from_field = 'banner'";
        assert_eq!(count(links).await, 0, "the relation row was rolled back");
        sql("DROP TRIGGER refuse_banner ON headla_relations").await.unwrap();
        ok(&s, "POST", "/fields/posts", &admin, body).await;
    })
    .await;
}
