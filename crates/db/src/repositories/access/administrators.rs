//! At least one active administrator always remains (issue #508). A write that could take an administrator away (a
//! change of a person, a removed person or role) holds the Administrator role's row first, so two such writes run one
//! after the other, and is refused inside its own transaction when it leaves no active administrator.

use crate::{db_err, Tx};
use headla_core::{last_administrator, ApiResult};

/// Active people in the Administrator role. Their way to sign in needs no count here: no account loses its last way to
/// sign in (a password is never emptied, and the last linked provider is not unlinked: `auth/identities.rs`).
const ACTIVE: &str = "SELECT count(DISTINCT u.id) FROM headla_users u
     JOIN headla_user_roles ur ON ur.user_id = u.id
     JOIN headla_roles r ON r.id = ur.role_id
     WHERE r.is_superuser AND u.status = 'active'";

/// The number of active administrators when the write starts; taken before the write, inside its transaction.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Before(i64);

async fn count(tx: &mut Tx) -> ApiResult<i64> {
    sqlx::query_scalar(ACTIVE)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))
}

/// Hold the Administrator role's row until the transaction ends (two such writes wait for each other; a membership
/// added meanwhile does not), then count the active administrators. Call it before the write.
pub(crate) async fn hold(tx: &mut Tx) -> ApiResult<Before> {
    sqlx::query("SELECT id FROM headla_roles WHERE is_superuser ORDER BY id FOR NO KEY UPDATE")
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    Ok(Before(count(tx).await?))
}

/// After the write: refused when it took the last active administrator away. A project that had none (before the
/// first-run setup) is not held to the rule.
pub(crate) async fn still_one(tx: &mut Tx, before: Before) -> ApiResult<()> {
    if takes_the_last(before.0, count(tx).await?) {
        return Err(last_administrator());
    }
    Ok(())
}

/// Did a write that started with `before` active administrators and ended with `after` take the last one away?
fn takes_the_last(before: i64, after: i64) -> bool {
    before > 0 && after == 0
}

#[cfg(test)]
mod tests {
    use super::takes_the_last;

    #[test]
    fn only_a_write_that_leaves_none_of_some_is_refused() {
        // (before, after, refused)
        let cases = [
            (1, 0, true),
            (2, 0, true),
            (1, 1, false),
            (2, 1, false),
            (0, 0, false),
            (0, 1, false),
        ];
        for (before, after, refused) in cases {
            assert_eq!(
                takes_the_last(before, after),
                refused,
                "{before} before, {after} after"
            );
        }
    }
}
