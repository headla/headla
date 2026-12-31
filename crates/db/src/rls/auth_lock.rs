//! One lock per database for the `auth` functions that every project schema of the database shares (issues #571, #567).
//!
//! `CREATE OR REPLACE FUNCTION auth.*` (project start) locks the functions one by one in AccessExclusive mode, in the order
//! they are written. `CREATE POLICY ... auth.roles() ... auth.uid()` (a policy rebuild, or a dump that is loaded) locks the
//! functions it names in AccessShare mode, in the order of its expression. Two such transactions of two projects can each
//! hold a function the other waits for: "deadlock detected". The writer takes this advisory lock exclusively and every
//! policy writer takes it shared, so a writer of policies waits for a start to finish (and the other way round), while
//! two projects that rebuild their policies still run side by side. Advisory locks belong to one database, as does the
//! `auth` schema, so projects in other databases never wait for each other.

//! The key `7212025` sits next to the setup lock `7212024` of `pool.rs`, which a project holds for its whole start.

/// Takes the lock shared until the end of the transaction: run it before creating policies.
pub const SHARE_AUTH_FUNCTIONS: &str = "SELECT pg_advisory_xact_lock_shared(7212025)";

/// Takes the lock exclusively until the end of the transaction: run it before writing the `auth` functions.
pub(crate) const WRITE_AUTH_FUNCTIONS: &str = "SELECT pg_advisory_xact_lock(7212025)";

#[cfg(test)]
mod tests {
    use super::*;

    fn key(statement: &str) -> &str {
        statement
            .rsplit_once('(')
            .and_then(|(_, rest)| rest.strip_suffix(')'))
            .unwrap_or_default()
    }

    #[test]
    fn the_writer_and_the_policy_writers_take_one_lock_that_is_not_the_setup_lock() {
        assert_eq!(key(SHARE_AUTH_FUNCTIONS), "7212025");
        assert_eq!(key(WRITE_AUTH_FUNCTIONS), "7212025");
        assert!(SHARE_AUTH_FUNCTIONS.contains("_xact_lock_shared("));
        assert!(WRITE_AUTH_FUNCTIONS.contains("_xact_lock("));
    }
}
