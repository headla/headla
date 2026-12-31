//! A database that stops answering in the middle of a request (issue #1408): the memberships of roles, which every look at the
//! permissions reads, can be read a given number of times and then fail.

use sqlx::PgPool;

/// The memberships behind a view, whose function counts each read and fails after `reads_allowed.n` of them. The permissions are read in
/// a read-only transaction, which may write no row and no sequence, so each read is counted by an advisory lock that its connection
/// keeps: the key is the table `reads_allowed` (the upper 32 bits), the round and the number of the read in it.
const VIEW: &str = "
    ALTER TABLE headla_user_roles RENAME TO memberships;
    CREATE TABLE reads_allowed (round bigint NOT NULL, n bigint NOT NULL);
    INSERT INTO reads_allowed VALUES (0, 1000000);
    CREATE FUNCTION read_memberships() RETURNS SETOF memberships LANGUAGE plpgsql VOLATILE AS $f$
    DECLARE
        counter oid := 'reads_allowed'::regclass;
        allowed reads_allowed;
        done bigint;
    BEGIN
        SELECT * INTO allowed FROM reads_allowed;
        SELECT count(DISTINCT objid) INTO done FROM pg_locks
            WHERE locktype = 'advisory' AND classid = counter AND objid::bigint >> 16 = allowed.round;
        IF done >= allowed.n THEN
            RAISE EXCEPTION 'the database does not answer';
        END IF;
        PERFORM pg_advisory_lock_shared((counter::bigint << 32) | (allowed.round << 16) | done);
        RETURN QUERY SELECT * FROM memberships;
    END $f$;
    CREATE VIEW headla_user_roles AS SELECT * FROM read_memberships();";

/// The reads of the memberships in the throwaway schema of one test; nothing can write them any more.
#[derive(Debug)]
pub struct MembershipReads<'a>(&'a PgPool);

impl<'a> MembershipReads<'a> {
    /// Count the reads from now on; none fails before [`MembershipReads::allow`].
    pub async fn counted(pool: &'a PgPool) -> Self {
        run(pool, VIEW.into()).await;
        MembershipReads(pool)
    }

    /// Let the next `reads` reads answer and every later one fail.
    pub async fn allow(&self, reads: u32) {
        let sql = format!("UPDATE reads_allowed SET round = round + 1, n = {reads}");
        run(self.0, sql).await;
    }
}

async fn run(pool: &PgPool, sql: String) {
    let done = sqlx::raw_sql(sqlx::AssertSqlSafe(sql)).execute(pool).await;
    assert!(done.is_ok(), "{done:?}");
}
