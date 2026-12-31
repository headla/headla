//! PostgreSQL storage: real tables per collection, a real foreign key, Argon2id hashes.

use crate::report::Report;
use headla::Started;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::local("storage", 540)];

pub async fn check(local: &Started, r: &mut Report) {
    let schema = local
        .db
        .pg_schema
        .clone()
        .unwrap_or_else(|| "public".into());
    let pool = local.db.pool.clone();
    let result: Result<(i64, i64, String, String), sqlx::Error> = async {
        let tables: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM information_schema.tables WHERE table_schema = $1 AND table_name IN
             ('articles', 'authors', 'site_settings', 'headla_collections', 'headla_fields', 'headla_relations',
              'headla_users', 'headla_roles', 'headla_user_roles', 'headla_grants', 'headla_row_policies', 'headla_activity')",
        )
        .bind(&schema)
        .fetch_one(&pool)
        .await?;
        let fks: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM information_schema.table_constraints WHERE table_schema = $1
             AND table_name = 'articles' AND constraint_type = 'FOREIGN KEY'",
        )
        .bind(&schema)
        .fetch_one(&pool)
        .await?;
        let hash: String = sqlx::query_scalar("SELECT password_hash FROM headla_users WHERE email = $1")
            .bind("admin@example.com")
            .fetch_one(&pool)
            .await?;
        let kind: String = sqlx::query_scalar(
            "SELECT data_type FROM information_schema.columns WHERE table_schema = $1 AND table_name = 'articles' AND column_name = 'author'",
        )
        .bind(&schema)
        .fetch_one(&pool)
        .await?;
        Ok((tables, fks, hash, kind))
    }
    .await;
    match result {
        Ok((tables, fks, hash, kind)) => {
            let argon = hash.starts_with("$argon2id$");
            r.record(
                "storage",
                tables == 12 && fks >= 1 && argon && kind == "bigint",
                format!("PostgreSQL schema {schema}: {tables}/12 tables (one per collection plus headla_* system tables), articles.author is a {kind} foreign key ({fks} FK), passwords stored as Argon2id: {argon}"),
            );
        }
        Err(e) => r.record("storage", false, format!("PostgreSQL check failed: {e}")),
    }
}
