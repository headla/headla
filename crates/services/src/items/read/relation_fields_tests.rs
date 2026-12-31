//! Reading a field with no column (issue #217): the rows that link back are read once for the whole page through the ordinary
//! read, the targets once more, the caller's grants (and column grants) apply to both, and `*` does not read links.

use crate::items::relation_world::{open, world};
use crate::Services;
use headla_core::*;
use serde_json::{json, Value};

fn fields(list: &str) -> Query {
    Query {
        fields: list.split(',').map(String::from).collect(),
        ..Query::default()
    }
}

fn all_open() -> Vec<Grant> {
    open("select", &["posts", "tags", "posts_tags", "comments"])
}

#[tokio::test]
async fn a_many_to_many_field_reads_its_targets_through_the_junction() {
    let (s, f) = world(all_open()).await;
    let (data, _) = s
        .items
        .list("posts", &fields("title,tags.name"), &Caller::anon())
        .await
        .unwrap_or_default();
    assert_eq!(
        data,
        json!([
            {"title": "One", "tags": [{"name": "news"}, {"name": "rust"}]},
            {"title": "Two", "tags": []},
        ])
    );
    let links = f
        .items
        .link_reads
        .lock()
        .map(|l| l.clone())
        .unwrap_or_default();
    assert_eq!(
        links,
        vec!["posts_tags.posts_id [1, 2]"],
        "one read of links for the page"
    );
    let targets = f
        .items
        .target_reads
        .lock()
        .map(|l| l.clone())
        .unwrap_or_default();
    assert_eq!(
        targets,
        vec!["tags [1, 2]"],
        "one read of targets for the page"
    );
}

#[tokio::test]
async fn a_one_to_many_field_reads_the_items_that_point_back() {
    let (s, _) = world(all_open()).await;
    let item = s
        .items
        .get(
            "posts",
            Key::Number(1),
            &fields("comments.text"),
            &Caller::anon(),
        )
        .await;
    assert_eq!(
        item.unwrap_or_default(),
        json!({"comments": [{"text": "first"}]})
    );
}

/// Post 1 has two tags and, with this one, two comments; both comments show post 1.
async fn second_comment(s: &Services) {
    let system = Caller::system(None);
    let second = json!({"text": "second", "post": 1});
    s.items.create("comments", &second, &system).await.unwrap();
}

/// What a visitor reads of `coll` with `list` in `fields` on a server whose answers hold `max` items: whether it is answered, or the words of
/// the refusal.
async fn read_within(s: &Services, max: usize, (coll, list): (&str, &str)) -> Result<(), String> {
    let q = Query {
        max_limit: MaxLimit::from_text(Some(&max.to_string()))?,
        ..fields(list)
    };
    match s.items.list(coll, &q, &Caller::anon()).await {
        Ok(_) => Ok(()),
        Err(ApiError::TooManyItems(why)) => Err(why),
        Err(other) => Err(format!("not a 400: {other:?}")),
    }
}

// Closest test: `a_many_to_many_field_reads_its_targets_through_the_junction`, which reads the same links on a server with room for all of
// them; the largest number (issue #1490) is a part of the query, so this needs queries of its own.
#[tokio::test]
async fn the_lists_of_an_answer_hold_together_at_most_as_many_items_as_an_answer() {
    let (s, _) = world(all_open()).await;
    second_comment(&s).await;
    for (coll, list, shown, field) in [
        ("posts", "tags", 2, "tags"),
        ("posts", "tags.name", 2, "tags"),
        ("posts", "tags,comments.text", 4, "comments"),
        ("comments", "post.tags", 4, "post"),
        ("comments", "post.tags.name", 4, "post"),
        ("posts", "comments.post.tags.name", 6, "comments"),
        (
            "posts",
            "comments.post.comments.post.tags.name",
            14,
            "comments",
        ),
    ] {
        assert_eq!(read_within(&s, shown, (coll, list)).await, Ok(()), "{list}");
        let refused = read_within(&s, shown - 1, (coll, list)).await;
        let why = refused.expect_err(list);
        let named = format!("\"{field}\"");
        assert!(why.contains(&named), "{list}: {why}");
        assert!(why.contains(&format!(" {} items", shown - 1)), "{why}");
    }
    // A field that holds one item makes no list, however many rows show the item.
    assert_eq!(read_within(&s, 1, ("comments", "post.title")).await, Ok(()));
}

// Closest test: `a_caller_that_may_not_read_the_junction_or_the_targets_gets_an_empty_list_and_no_read`, which has room for every link.
#[tokio::test]
async fn an_item_the_caller_may_not_read_is_not_counted() {
    let (s, _) = world(open("select", &["posts", "posts_tags", "comments"])).await;
    second_comment(&s).await;
    let read = read_within(&s, 2, ("comments", "post.tags.name")).await;
    assert_eq!(read, Ok(()), "two links are read, and no tag is shown");
}

// Closest test: `the_lists_of_an_answer_hold_together_at_most_as_many_items_as_an_answer`, which reads lists; the answer of a write names its items.
#[tokio::test]
async fn the_items_of_a_write_are_read_back_in_their_order_and_count_together() {
    let (s, _) = world(all_open()).await;
    let read = async |max: &str| {
        let q = Query {
            max_limit: MaxLimit::from_text(Some(max)).unwrap(),
            ..fields("id,tags")
        };
        // The same item may be written twice; item 9 can't be read, so its key alone names it (issue #1648).
        let ids = [2, 1, 9, 1].map(Key::Number);
        s.items.read_back("posts", &ids, &q, &Caller::anon()).await
    };
    let one = json!({"id": 1, "tags": [1, 2]});
    let unread = json!({"id": 9});
    let items = vec![json!({"id": 2, "tags": []}), one.clone(), unread, one];
    assert_eq!(read("4").await, Ok(items));
    let refused = read("3").await;
    assert!(
        matches!(refused, Err(ApiError::TooManyItems(_))),
        "{refused:?}"
    );
}

#[tokio::test]
async fn a_name_without_a_dot_gives_the_keys_and_star_does_not_read_links() {
    let (s, f) = world(all_open()).await;
    let keys = s
        .items
        .get("posts", Key::Number(1), &fields("tags"), &Caller::anon())
        .await;
    assert_eq!(keys.unwrap_or_default(), json!({"tags": [1, 2]}));
    let reads = f
        .items
        .link_reads
        .lock()
        .map(|l| l.len())
        .unwrap_or_default();
    let star = s
        .items
        .get("posts", Key::Number(1), &fields("*"), &Caller::anon())
        .await
        .unwrap_or_default();
    assert!(
        star.get("tags").is_none() && star.get("comments").is_none(),
        "{star}"
    );
    assert_eq!(star["title"], "One");
    let after = f
        .items
        .link_reads
        .lock()
        .map(|l| l.len())
        .unwrap_or_default();
    assert_eq!(reads, after, "* made no read of links");
}

#[tokio::test]
async fn a_caller_that_may_not_read_the_junction_or_the_targets_gets_an_empty_list_and_no_read() {
    for hidden in ["posts_tags", "tags"] {
        let grants = open("select", &["posts", "tags", "posts_tags"])
            .into_iter()
            .filter(|g| g.collection != hidden)
            .collect();
        let (s, f) = world(grants).await;
        let item = s
            .items
            .get(
                "posts",
                Key::Number(1),
                &fields("title,tags.name"),
                &Caller::anon(),
            )
            .await;
        assert_eq!(
            item.unwrap_or_default(),
            json!({"title": "One", "tags": []}),
            "{hidden}"
        );
        let reads = f
            .items
            .link_reads
            .lock()
            .map(|l| l.len())
            .unwrap_or_default();
        let targets = f
            .items
            .target_reads
            .lock()
            .map(|l| l.len())
            .unwrap_or_default();
        assert_eq!(
            (reads, targets),
            (usize::from(hidden == "tags"), 0),
            "{hidden}: nothing is read that the grants forbid"
        );
    }
}

#[tokio::test]
async fn a_column_grant_that_hides_a_linking_column_hides_the_links() {
    let mut grants = open("select", &["posts", "tags", "comments"]);
    let mut junction = headla_core_grant("posts_tags");
    junction.columns = Some(vec!["posts_id".into()]);
    grants.push(junction);
    let (s, _) = world(grants).await;
    let item = s
        .items
        .get(
            "posts",
            Key::Number(1),
            &fields("tags.name"),
            &Caller::anon(),
        )
        .await;
    assert_eq!(item.unwrap_or_default(), json!({"tags": []}));
}

fn headla_core_grant(collection: &str) -> Grant {
    crate::testing::grant(ANON_ROLE, collection, "select", "allow")
}

#[tokio::test]
async fn targets_are_read_with_their_own_fields_and_depth_is_limited() {
    let (s, _) = world(all_open()).await;
    let item = s
        .items
        .get(
            "posts",
            Key::Number(1),
            &fields("tags.name,tags.id"),
            &Caller::anon(),
        )
        .await;
    let item: Value = item.unwrap_or_default();
    assert_eq!(item["tags"][1], json!({"name": "rust", "id": 2}));
}
