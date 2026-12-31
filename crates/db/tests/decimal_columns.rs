//! The `double precision` columns of decimal fields made before decimals were exact become `numeric` at a start (issue #266): the values
//! are the shortest decimals, the row policies and the indexes that name the column are still there, and each field has its activity entry.
// Closest test: `an_older_project_starts_and_its_long_texts_are_indexed_after_the_start_while_writes_go_on` in `full_text_start.rs`, which
// also starts a project of an older build; it is about an index built after the start, and that file is at 240 lines, so these cases pass
// 300 with it. `the_column_is_numeric_and_a_new_decimal_field_adds_a_numeric_column` in `crates/server/tests/decimals.rs` is extended with
// the answers of the API; the merge gate's mutation run runs only the tests of the crate it mutates, so the conversion is proved here too.

mod common;
#[path = "common/old_decimals.rs"]
mod old_decimals;

use headla_db::Db;
use old_decimals::*;

async fn indexes(db: &Db) -> Vec<String> {
    texts(
        db,
        "SELECT indexdef FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'shop' ORDER BY 1",
    )
    .await
}

async fn policies(db: &Db) -> Vec<String> {
    texts(
        db,
        "SELECT tablename || '.' || policyname || ' ' || cmd FROM pg_policies
         WHERE schemaname = current_schema() AND qual LIKE '%price%' ORDER BY 1",
    )
    .await
}

async fn entries(db: &Db) -> Vec<String> {
    texts(
        db,
        "SELECT action || ' ' || collection || ' ' || item FROM headla_activity WHERE action = 'update' ORDER BY id",
    )
    .await
}

#[tokio::test]
async fn a_start_makes_the_double_precision_columns_of_decimal_fields_numeric_with_their_policies_and_indexes(
) {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_decimals_{}", std::process::id());
    let db = start(&schema).await;
    old_collection(&db, "shop").await;
    // A column no decimal field describes is the project's own: it keeps its type.
    run(&db, "ALTER TABLE shop ADD COLUMN ratio double precision").await;
    run(&db, "INSERT INTO shop (price, cost) VALUES (19.99, 0.1), (0.1::float8 + 0.2::float8, 1e21), (1234.50, -7.1), (NULL, NULL)").await;
    public_reads(&db, "shop", DEAR).await;
    // The row policy of another collection reads the column too.
    collection_beside(&db, "orders").await;
    public_reads(&db, "orders", Some(r#"{"thing": {"price": {"_gt": 10}}}"#)).await;
    let (made, secured) = (indexes(&db).await, policies(&db).await);
    assert_eq!((made.len(), secured.len()), (4, 2), "{made:?} {secured:?}");

    let again = start(&schema).await;
    assert_eq!(
        column_types(&again).await,
        [
            "shop.cost numeric",
            "shop.price numeric",
            "shop.ratio double precision"
        ]
    );
    let values = "SELECT COALESCE(price::text, 'none') || ' ' || COALESCE(cost::text, 'none') FROM shop ORDER BY id";
    assert_eq!(
        texts(&again, values).await,
        [
            "19.99 0.1",
            "0.30000000000000004 1000000000000000000000",
            "1234.5 -7.1",
            "none none"
        ]
    );
    assert_eq!(indexes(&again).await, made, "the same indexes");
    assert_eq!(policies(&again).await, secured, "the same policies");
    assert_eq!(public_prices(&again).await, ["19.99", "1234.5"]);
    let logged = ["update fields shop.cost", "update fields shop.price"];
    assert_eq!(entries(&again).await, logged);

    let third = start(&schema).await;
    assert_eq!(entries(&third).await, logged, "nothing is left to convert");
    third.pool.close().await;
    again.pool.close().await;
    db.drop_schema().await;
}

#[tokio::test]
async fn a_column_postgresql_refuses_to_change_stays_as_it_was_and_the_others_are_converted() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = format!("headla_it_decimals_kept_{}", std::process::id());
    let db = start(&schema).await;
    old_collection(&db, "shop").await;
    old_collection(&db, "stock").await;
    public_reads(&db, "shop", DEAR).await;
    let secured = policies(&db).await;
    // A view the owner of the database made: PostgreSQL does not change the type of a column a view reads.
    run(&db, "CREATE VIEW own_report AS SELECT price FROM shop").await;

    let again = start(&schema).await;
    assert_eq!(
        column_types(&again).await,
        [
            "own_report.price double precision",
            "shop.cost double precision",
            "shop.price double precision",
            "stock.cost numeric",
            "stock.price numeric"
        ]
    );
    assert_eq!(policies(&again).await, secured, "shop is still secured");
    let stock = ["update fields stock.cost", "update fields stock.price"];
    assert_eq!(entries(&again).await, stock);

    // The next start converts it once nothing is in the way.
    run(&again, "DROP VIEW own_report").await;
    let third = start(&schema).await;
    assert!(column_types(&third)
        .await
        .iter()
        .all(|c| c.ends_with(" numeric")));
    let read = third.load_snapshot().await.unwrap().collections;
    let read = read.iter().flat_map(|c| {
        let own = c.indexes.iter();
        own.map(|i| format!("{}: {}", c.collection, i.name))
    });
    let own = [
        "shop: shop_price_cost_62a45af3",
        "stock: stock_price_cost_b30f9487",
    ];
    assert_eq!(read.collect::<Vec<_>>(), own, "each its own index");
    third.pool.close().await;
    again.pool.close().await;
    db.drop_schema().await;
}
