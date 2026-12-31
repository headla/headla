//! The data model editor (issue #4): a small blog schema (posts, tags, comments) built entirely through the admin and the
//! API. Collections and fields are made in the dialogs, a many-to-many (with its junction collection) and a one-to-many are
//! made from the relation recipes after reading their SQL preview, a field is moved up, a collection is deleted after a
//! confirmation that lists what is lost, and the activity log has every change. The blog is cleaned away at the end.

use super::{order_look, order_ui, ui};
use crate::steps::prelude::*;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[StepInfo] = &[StepInfo::new("data-model", 390)];

fn names(fields: &Value) -> Vec<String> {
    fields
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|f| f["field"].as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// The collections and their fields, as the browser makes them.
async fn build(a: &Admin) -> Result<String, String> {
    ui::new_collection(a, "posts").await?;
    // Issue #358: the Choices box of a text field is labelled "Choices" by its own message, not by the list message of the field list.
    ui::fill_field(a, "title", "string").await?;
    let box_label = ui::choices_label(a).await?;
    if box_label != "Choices" {
        return Err(format!(
            "the Choices box of a text field is labelled {box_label:?}, not \"Choices\""
        ));
    }
    ui::finish_field(a, "title").await?;
    ui::new_collection(a, "tags").await?;
    ui::new_field(a, "name", "string").await?;
    a.goto("/admin/model/posts").await?;
    a.wait("[data-testid=fields-table]").await?;
    let (said, sql) = ui::relation(a, "m2m", "tags", None).await?;
    if !said.contains("posts and tags are linked through posts_tags")
        || !sql.contains("CREATE TABLE \"posts_tags\"")
        || !sql.contains("REFERENCES \"tags\"")
    {
        return Err(format!(
            "the many-to-many dialog says \"{said}\" with SQL {sql}"
        ));
    }
    ui::save(a).await?;
    Ok(format!(
        "a many-to-many said \"{said}\" and its preview made the junction table"
    ))
}

/// The one-to-many through the dialog: a post has many comments, each holds the id of its post.
async fn one_to_many(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    let made = json!({"collection": "comments", "fields": [{"field": "text", "type": "string"}]});
    t.call(
        Request::new("POST", "/collections")
            .token(Some(token))
            .body(made),
    )
    .await;
    a.goto("/admin/model/posts").await?;
    a.wait("[data-testid=fields-table]").await?;
    let (said, sql) =
        ui::relation(a, "o2m", "comments", Some(("relation-field-o2m", "post"))).await?;
    if !sql.contains("ALTER TABLE \"comments\" ADD COLUMN \"post\"") {
        return Err(format!("the one-to-many preview says {sql}"));
    }
    ui::save(a).await?;
    Ok(said)
}

/// The blog works through the API: a post, a tag, a link, and the post read back through the junction.
async fn blog_works(t: &Target, token: &str) -> Result<String, String> {
    let links = t.data(token, "GET", "/fields/posts_tags", Value::Null).await;
    if names(&links) != ["id", "posts_id", "tags_id", "link_order"] {
        return Err(format!("the junction has the fields {:?}", names(&links)));
    }
    let comment = t.data(token, "GET", "/fields/comments/post", Value::Null).await;
    if comment["schema"]["foreign_key_table"] != "posts" {
        return Err(format!(
            "comments.post points at {}",
            comment["schema"]["foreign_key_table"]
        ));
    }
    let post = t.data(token, "POST", "/items/posts", json!({"title": "Hello"})).await["id"].clone();
    let tag = t.data(token, "POST", "/items/tags", json!({"name": "news"})).await["id"].clone();
    t.data(token,
        "POST",
        "/items/posts_tags",
        json!({"posts_id": post, "tags_id": tag}),
    )
    .await;
    let read = t.data(token,
        "GET",
        "/items/posts_tags?fields=posts_id.title,tags_id.name",
        Value::Null,
    )
    .await;
    if read != json!([{"posts_id": {"title": "Hello"}, "tags_id": {"name": "news"}}]) {
        return Err(format!("the post read through the junction: {read}"));
    }
    Ok("a post and a tag were linked and read back through posts_tags".into())
}

/// The fields and the collections are put in order by dragging a handle and with the keys (issue #490, `order_ui.rs`), the order stays
/// after a reload, and a refused save puts it back; on a phone the handle is 44 px and a long press picks a row up (`order_look.rs`).
async fn reorder(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    t.data(token,
        "POST",
        "/fields/posts",
        json!({"field": "body", "type": "text"}),
    )
    .await;
    let fields = order_ui::fields(a, t, token, "posts").await?;
    let phone = order_look::phone(a, t, token, "posts").await?;
    let collections = order_ui::collections(a, t, token).await?;
    let tooltip = order_look::tooltip(a, "posts").await?;
    order_look::pictures(a, "posts").await?;
    Ok(format!("{fields}; {phone}; {collections}; {tooltip}"))
}

/// Deleting the collection shows what is lost, and then removes it.
async fn delete_with_confirmation(a: &Admin, t: &Target, token: &str) -> Result<String, String> {
    a.goto("/admin/model/posts").await?;
    let menu = a.pick_from_menu("[data-testid=page-menu]", "[data-testid=delete-collection]").await?;
    a.wait("[data-testid=confirm-losses]").await?;
    let lost = a.text("[data-testid=confirm-losses]").await?;
    if !lost.contains("item will be deleted")
        || !lost.contains("posts_tags.posts_id will lose its link")
    {
        return Err(format!("the confirmation lists: {lost}"));
    }
    a.click("[data-testid=confirm-yes]").await?;
    a.wait_until(
        "the list of collections",
        "location.pathname === '/admin/model'",
    )
    .await?;
    let gone = t
        .call(Request::new("GET", "/collections/posts").token(Some(token)))
        .await;
    if gone.status != 403 {
        return Err(format!("posts is still there: {}", gone.status));
    }
    Ok(format!(
        "the confirmation listed \"{}\"{}",
        lost.replace('\n', " | "),
        crate::driver::noted(&[menu])
    ))
}

/// Every change of the schema is in the activity log.
async fn logged(t: &Target, token: &str) -> Result<String, String> {
    let log = t.data(token, "GET", "/activity?limit=200", Value::Null).await;
    let seen = headla_testkit::http::activity_lines(&log);
    for want in [
        "create collections posts",
        "create collections tags",
        "create relations posts_tags",
        "create relations comments.post",
        "update fields posts",
        "update collections order",
        "delete collections posts",
    ] {
        if !seen.iter().any(|s| s == want) {
            return Err(format!("the activity log has no \"{want}\""));
        }
    }
    Ok("the activity log has the collections, both relations, the new order and the delete".into())
}

async fn run(a: &Admin, t: &Target) -> Result<String, String> {
    t.then_drop(&["posts_tags", "tags", "comments", "posts", "drag_a", "drag_b"], async |token| {
        let first = build(a).await?;
        let second = one_to_many(a, t, token).await?;
        let works = blog_works(t, token).await?;
        let moved = reorder(a, t, token).await?;
        let deleted = delete_with_confirmation(a, t, token).await?;
        let log = logged(t, token).await?;
        Ok(format!("posts and tags were made in the admin with a SQL preview each; {first}; a one-to-many said \"{second}\"; {works}; {moved}; {deleted}; {log}"))
    })
    .await
}

pub(crate) async fn data_model(a: &Admin, t: &Target, r: &mut Report) {
    match run(a, t).await {
        Ok(d) => r.record("data-model", true, d),
        Err(e) => r.record("data-model", false, format!("{e} (at {})", a.path().await)),
    }
}
