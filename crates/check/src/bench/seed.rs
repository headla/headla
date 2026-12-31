//! The data set: made through the API (collections and relations, as a person would make them) and filled with SQL, because
//! a hundred thousand items one request at a time would take longer than the benchmark. Teams have authors, authors have posts: a
//! deep read of a post goes two relation levels (post, author, team).

use super::http::Api;
use super::scenarios::Data;
use serde_json::{json, Value};
use sqlx::postgres::PgPoolOptions;

const TEAMS: u64 = 20;
const AUTHORS: u64 = 1_000;

/// The collections and their relations.
async fn model(api: &Api) -> Result<(), String> {
    let collections = [
        ("bench_teams", json!([{"field": "name", "type": "string"}])),
        (
            "bench_authors",
            json!([{"field": "name", "type": "string"}]),
        ),
        (
            "bench_posts",
            json!([{"field": "title", "type": "string"}, {"field": "status", "type": "string"},
                   {"field": "views", "type": "integer"}, {"field": "body", "type": "text"}]),
        ),
    ];
    for (name, fields) in collections {
        post(
            api,
            "/collections",
            // Number keys, as in every earlier run, so the numbers compare (the data set is written with counted keys).
            json!({"collection": name, "meta": {"id_type": "number"}, "fields": fields}),
        )
        .await?;
    }
    for (from, to, field) in [
        ("bench_authors", "bench_teams", "team"),
        ("bench_posts", "bench_authors", "author"),
    ] {
        post(
            api,
            "/relations",
            json!({"kind": "m2o", "collection": from, "related": to, "field": field}),
        )
        .await?;
    }
    Ok(())
}

/// The index of the list (issue #222): `status` then `views`, made through the API as a person would make it.
pub async fn index_the_list(api: &Api) -> Result<(), String> {
    post(
        api,
        "/indexes/bench_posts",
        json!({"fields": ["status", "views"]}),
    )
    .await
}

pub(super) async fn post(api: &Api, path: &str, body: Value) -> Result<(), String> {
    let a = api.call("POST", path, Some(&body)).await;
    if a.ok() {
        Ok(())
    } else {
        Err(format!(
            "POST {path} gave {} {}",
            a.status,
            String::from_utf8_lossy(&a.bytes)
        ))
    }
}

/// The statements that fill the three tables of `schema` (a name made here, never typed by a person).
fn fill(schema: &str, posts: u64) -> Vec<String> {
    let s = format!("\"{schema}\"");
    vec![
        format!("INSERT INTO {s}.bench_teams (name) SELECT 'team ' || g FROM generate_series(1, {TEAMS}) g"),
        format!(
            "INSERT INTO {s}.bench_authors (name, team) SELECT 'author ' || g, 1 + g % {TEAMS} FROM generate_series(1, {AUTHORS}) g"
        ),
        format!(
            "INSERT INTO {s}.bench_posts (title, status, views, body, author) \
             SELECT 'Post ' || g || ' topic' || (g % 400), CASE WHEN g % 3 = 0 THEN 'draft' ELSE 'published' END, \
                    (g::bigint * 7919) % 100000, repeat('lorem ipsum dolor sit amet ', 20), 1 + g % {AUTHORS} \
             FROM generate_series(1, {posts}) g"
        ),
        format!("ANALYZE {s}.bench_posts"),
        format!("ANALYZE {s}.bench_authors"),
    ]
}

/// Make the collections and fill them with `posts` posts; the size of what was made.
pub async fn seed(
    api: &Api,
    (database_url, schema): (&str, &str),
    posts: u64,
) -> Result<Data, String> {
    model(api).await?;
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(database_url)
        .await
        .map_err(|e| format!("could not reach PostgreSQL to fill the data set: {e}"))?;
    for statement in fill(schema, posts) {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .execute(&pool)
            .await
            .map_err(|e| format!("filling the data set failed: {e}"))?;
    }
    pool.close().await;
    Ok(Data {
        posts,
        authors: AUTHORS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_statements_fill_teams_authors_and_the_posts_asked_for_in_the_schema() {
        let all = fill("headla_bench_1", 100_000);
        assert_eq!(all.len(), 5);
        assert!(all.iter().all(|s| s.contains("\"headla_bench_1\".")));
        assert!(all[2].contains("generate_series(1, 100000)"));
        assert!(all[1].contains(&format!("generate_series(1, {AUTHORS})")));
        assert!(
            all[3].starts_with("ANALYZE"),
            "the planner knows the sizes before the load"
        );
    }
}
