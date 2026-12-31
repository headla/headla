//! Which scheduled change is due next, and that each time it is taken up counts (issue #1856): one that never comes to its end does not stand before
//! the others, and the changes of one item keep their order.
//!
//! The closest test is `shared_row_reads_and_changes_answer_what_they_did` in `repository_rows.rs`: its `schedule_steps` read one change that is
//! due, and that file is at the length limit.

mod common;

use headla_core::items::revisions::Kept;
use headla_core::Key;
use headla_db::{PgRevisionRepository, RevisionRepository};
use serde_json::json;

#[tokio::test]
async fn a_change_that_was_tried_comes_after_the_others_and_before_the_later_ones_of_its_item() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let db = common::fresh("due_changes").await;
    let made = "INSERT INTO headla_collections (collection) VALUES ('notes');
        CREATE TABLE notes (id bigint PRIMARY KEY); INSERT INTO notes VALUES (1), (2)";
    sqlx::raw_sql(made).execute(&db.pool).await.unwrap();
    let revisions = PgRevisionRepository { db: db.clone() };
    let kept = Kept {
        fields: json!({}),
        presets: vec![],
    };
    let mut keys = vec![];
    // The second is a later change of the first item.
    for (item, at) in [(1, 0), (1, 1), (2, 2)] {
        let plan = (at, "change", &kept, None);
        let set = revisions.add_schedule("notes", Key::Number(item), plan, None);
        keys.push(set.await.unwrap().id);
    }
    let (first, later, other) = (keys[0], keys[1], keys[2]);
    let next = async |tried: &[i64]| {
        let next = revisions.next_due(tried).await.unwrap();
        next.map(|s| (s.id, s.tries))
    };
    let taken = [
        next(&[]).await,
        next(&[]).await,
        next(&[]).await,
        next(&[first, other]).await,
    ];
    let cancelled = revisions.cancel_schedule("notes", Key::Number(1), first);
    let cancelled = cancelled.await;
    let after = next(&[]).await;
    db.drop_schema().await;

    assert_eq!(
        taken,
        [Some((first, 1)), Some((other, 1)), Some((first, 2)), None]
    );
    assert_eq!((cancelled, after), (Ok(true), Some((later, 1))));
}
