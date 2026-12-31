//! What the demo stores beside its content: its access, the order of its collections and that it was made.

use crate::repositories::shared::rows::RunIn;
use crate::Tx;
use headla_core::*;

/// Store the demo grants and row policies.
pub(super) async fn access(tx: &mut Tx, grants: &[Grant], policies: &[RowPolicy]) -> ApiResult<()> {
    for g in grants {
        sqlx::query("INSERT INTO headla_grants (role_id, collection, privilege, effect, columns) VALUES ($1, $2, $3, $4, $5)")
            .bind(&g.role_id)
            .bind(&g.collection)
            .bind(&g.privilege)
            .bind(&g.effect)
            .bind(&g.columns)
            .run_in(tx)
            .await?;
    }
    for p in policies {
        sqlx::query("INSERT INTO headla_row_policies (role_id, collection, privilege, name, using_expr, check_expr) VALUES ($1, $2, $3, $4, $5, $6)")
            .bind(&p.role_id)
            .bind(&p.collection)
            .bind(&p.privilege)
            .bind(&p.name)
            .bind(&p.using_expr)
            .bind(&p.check_expr)
            .run_in(tx)
            .await?;
    }
    Ok(())
}

/// Order the collections, start the activity log fresh and mark the project as seeded.
pub(super) async fn project(tx: &mut Tx, order: &[&str]) -> ApiResult<()> {
    for (i, c) in order.iter().enumerate() {
        sqlx::query("UPDATE headla_collections SET sort = $2 WHERE collection = $1")
            .bind(c)
            .bind(i as i32 + 1)
            .run_in(tx)
            .await?;
    }
    // The entries the seeding itself wrote: the list is append-only, so this goes through the one
    // function that may remove entries.
    sqlx::query("SELECT headla_forget_activity(now() + interval '1 hour')")
        .run_in(tx)
        .await?;
    sqlx::query(
        "UPDATE headla_settings SET seeded = true, demo = true, project_name = 'Headla Demo', two_factor_offer_closed = true WHERE id = 1",
    )
    .run_in(tx)
    .await
}
