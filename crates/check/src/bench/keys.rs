//! What the ID types cost (issue #286): the same number of rows as the posts of the data set (100,000) inserted into a collection with
//! random UUID keys (version 4) and one with time-ordered UUID keys (version 7), the keys made by Headla's one key generator
//! (`id_types::of(..).new_key()`), in batches of a thousand as a busy import writes them. Recorded: how long the inserts took and how
//! big the primary key index is after. A random key lands anywhere in the index, so its pages split and stay half full; a time-ordered
//! key goes at the end. The numbers have no budget: they are written in the report and in `docs/performance.md`.

use super::http::Api;
use super::{number, Measured};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use std::time::Instant;

/// Rows written by one statement.
const BATCH: u64 = 1_000;

/// The two ID types compared: the ID type, the short name in the ids of its numbers, and the words of their labels.
const TYPES: [(&str, &str, &str); 2] = [
    ("uuid4", "v4", "random UUID (v4)"),
    ("uuid7", "v7", "time-ordered UUID (v7)"),
];

/// The table of one ID type's collection.
fn table(id_type: &str) -> String {
    format!("bench_keys_{id_type}")
}

/// The statement that writes one batch: the keys come as text and are cast, so the runner needs no UUID binding of its own.
fn insert_sql(schema: &str, id_type: &str) -> String {
    format!(
        "INSERT INTO \"{schema}\".\"{}\" (id, title) SELECT k::uuid, 'row' FROM unnest($1::text[]) k",
        table(id_type)
    )
}

/// The size of the primary key index of the table, in bytes.
fn index_size_sql(schema: &str, id_type: &str) -> String {
    format!(
        "SELECT pg_relation_size(indexrelid) FROM pg_index WHERE indisprimary AND indrelid = '\"{schema}\".\"{}\"'::regclass",
        table(id_type)
    )
}

/// `count` new keys of the ID type `id_type`, made the way the item service makes them.
fn keys(id_type: &str, count: u64) -> Vec<String> {
    let spec = headla::libs::core::model::id_types::of(id_type);
    (0..count)
        .filter_map(|_| spec.new_key())
        .map(|k| k.to_string())
        .collect()
}

/// Insert `rows` rows into the collection of `id_type`; the time it took in milliseconds and the index size in bytes.
async fn fill(pool: &PgPool, schema: &str, id_type: &str, rows: u64) -> Result<(f64, i64), String> {
    let statement = insert_sql(schema, id_type);
    let began = Instant::now();
    for done in (0..rows).step_by(BATCH as usize) {
        let batch = keys(id_type, BATCH.min(rows - done));
        sqlx::query(sqlx::AssertSqlSafe(statement.clone()))
            .bind(batch)
            .execute(pool)
            .await
            .map_err(|e| format!("inserting {id_type} keys failed: {e}"))?;
    }
    let took = began.elapsed().as_secs_f64() * 1000.0;
    let size: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(index_size_sql(schema, id_type)))
        .fetch_one(pool)
        .await
        .map_err(|e| format!("reading the index size of {id_type} failed: {e}"))?;
    Ok((took, size))
}

/// The two numbers of one ID type: `keys_<short>_insert_ms` and `keys_<short>_index_mb`.
fn numbers((short, words): (&str, &str), rows: u64, took: f64, size: i64) -> [Measured; 2] {
    [
        number(
            &format!("keys_{short}_insert_ms"),
            &format!("Insert {rows} rows, {words} keys"),
            "ms",
            took,
        ),
        number(
            &format!("keys_{short}_index_mb"),
            &format!("Primary key index, {words}"),
            "MB",
            size as f64 / 1_048_576.0,
        ),
    ]
}

/// Make the two collections through the API, fill each with `rows` rows, and give the four numbers.
pub async fn measure(
    api: &Api,
    (database_url, schema): (&str, &str),
    rows: u64,
) -> Result<Vec<Measured>, String> {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(database_url)
        .await
        .map_err(|e| format!("could not reach PostgreSQL for the key benchmark: {e}"))?;
    let mut out = vec![];
    for (id_type, short, words) in TYPES {
        let body = json!({"collection": table(id_type), "meta": {"id_type": id_type},
                          "fields": [{"field": "title", "type": "string"}]});
        super::seed::post(api, "/collections", body).await?;
        let (took, size) = fill(&pool, schema, id_type, rows).await?;
        out.extend(numbers((short, words), rows, took, size));
    }
    pool.close().await;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_is_one_statement_into_the_table_of_its_id_type_in_the_schema() {
        let sql = insert_sql("headla_bench_1", "uuid7");
        assert!(sql.starts_with("INSERT INTO \"headla_bench_1\".\"bench_keys_uuid7\" (id, title)"));
        assert!(sql.contains("unnest($1::text[])"));
        assert!(index_size_sql("headla_bench_1", "uuid4")
            .contains("'\"headla_bench_1\".\"bench_keys_uuid4\"'::regclass"));
    }

    #[test]
    fn the_numbers_are_named_after_the_version_of_each_id_type() {
        let ids: Vec<String> = TYPES
            .iter()
            .flat_map(|(_, short, words)| numbers((short, words), 10, 1.0, 1_048_576))
            .map(|m| m.id)
            .collect();
        assert_eq!(
            ids,
            [
                "keys_v4_insert_ms",
                "keys_v4_index_mb",
                "keys_v7_insert_ms",
                "keys_v7_index_mb"
            ]
        );
    }

    #[test]
    fn the_keys_are_those_of_the_generator_random_or_growing() {
        let version = |k: &String| k.chars().nth(14);
        let v4 = keys("uuid4", BATCH);
        let v7 = keys("uuid7", BATCH);
        assert_eq!((v4.len(), v7.len()), (1_000, 1_000));
        assert!(v4.iter().all(|k| version(k) == Some('4')));
        assert!(v7.iter().all(|k| version(k) == Some('7')));
        assert!(v7.windows(2).all(|w| w[0] < w[1]), "time-ordered keys grow");
    }
}
