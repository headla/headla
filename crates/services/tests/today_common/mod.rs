//! Shared by the tests of rules about a moment (`today.rs`) and of the cache (`cache.rs`): articles with a moment, and a public rule on it.

use headla_core::{Caller, Field, FieldType, Query};
use headla_testkit::Env;
use serde_json::{json, Value};

/// Articles get a moment, and the public reads those that start today or later.
pub async fn public_reads_from_today_on(env: &Env) {
    let sys = Caller::system(None);
    let starts = Field::new("starts_at", FieldType::DateTime);
    let schema = &env.services.schema;
    schema.create_field("articles", starts, &sys).await.unwrap();
    let rule = json!({"role": "anon", "collection": "articles", "privilege": "select", "name": "from today on",
        "using": {"starts_at": {"_gte": {"_fn": "today"}}}});
    let roles = &env.services.roles;
    roles.save_row_policy(None, &rule, &sys).await.unwrap();
}

/// Drafts (which no other rule shows the public) that start at `moments`.
pub async fn plant(env: &Env, moments: &[i64]) {
    sqlx::query(
        "INSERT INTO articles (status, title, slug, starts_at)
         SELECT 'draft', 'event', 'event-' || m, to_timestamp(m) FROM unnest($1::bigint[]) AS m",
    )
    .bind(moments)
    .execute(&env.db.pool)
    .await
    .unwrap();
}

/// How many planted events `caller` gets from the list of articles under `filter`.
pub async fn events(env: &Env, caller: &Caller, filter: Option<Value>) -> usize {
    let q = Query {
        filter,
        ..Query::default()
    };
    let (rows, _) = env
        .services
        .items
        .list("articles", &q, caller)
        .await
        .unwrap();
    let rows = rows.as_array().unwrap();
    rows.iter().filter(|r| r["title"] == "event").count()
}
