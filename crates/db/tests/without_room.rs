//! What PostgreSQL has no room for now can be tried again (issue #1856): the answer is a `503`, so a scheduled change that meets it still waits.
//!
//! The closest test is `a_read_of_a_single_item_that_finds_no_connection_can_be_tried_again` in `request_time.rs`. It cannot be extended: there
//! the pool of the server has no connection, here PostgreSQL itself refuses, and that file is near its length limit.

mod common;
#[path = "common/schema.rs"]
mod schema;

use headla_db::db_err;

#[tokio::test]
async fn what_postgresql_has_no_room_for_can_be_tried_again_and_a_limit_of_its_settings_cannot() {
    let Some(db) = schema::schema("without_room").await else {
        return;
    };
    let mut said = vec![];
    for refusal in [
        "DO $$ BEGIN RAISE EXCEPTION 'too many clients' USING ERRCODE = '53300'; END $$",
        "DO $$ BEGIN RAISE EXCEPTION 'temporary file limit' USING ERRCODE = '53400'; END $$",
    ] {
        let refused = sqlx::query(refusal).execute(&db.pool).await;
        let error = db_err(refused.expect_err("it is refused"), true);
        said.push((error.code(), error.passes()));
    }
    db.drop_schema().await;
    assert_eq!(
        said,
        [("TEMPORARILY_UNAVAILABLE", true), ("INTERNAL_ERROR", false)]
    );
}
