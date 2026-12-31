//! What every database of a PostgreSQL server shares, its databases and its roles, made when it is missing. No lock of one database holds
//! back a start in another, so a second start may make the same thing between the look-up and the `CREATE` (issues #1062 and #1104).

use crate::error::sql;
use crate::{ddl, DbError};
use sqlx::PgConnection;

/// A kind of thing the server has once for all its databases.
pub(crate) struct Shared {
    /// Asks whether the thing named `$1` is there.
    there: &'static str,
    /// What an error says when the server could not be asked.
    unread: &'static str,
    /// What an error says when the thing could not be made.
    unmade: &'static str,
}

pub(crate) const DATABASE: Shared = Shared {
    there: "SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)",
    unread: "could not look up the database",
    unmade: "could not create the database",
};

pub(crate) const ROLE: Shared = Shared {
    there: "SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = $1)",
    unread: "could not look up the database roles",
    unmade: "could not create a database role",
};

impl Shared {
    async fn is_there(&self, conn: &mut PgConnection, name: &str) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar(self.there)
            .bind(name)
            .fetch_one(conn)
            .await
    }

    /// Run the statement `create` when the thing named `name` is not there yet; true when this call made it. One that somebody else made
    /// in the meantime is there, so it is no error.
    pub(crate) async fn ensure(
        &self,
        conn: &mut PgConnection,
        name: &str,
        create: String,
    ) -> Result<bool, DbError> {
        if self.is_there(conn, name).await.map_err(sql(self.unread))? {
            return Ok(false);
        }
        let Err(refused) = ddl::run(conn, create).await else {
            return Ok(true);
        };
        // The look-up can fail too, after a lost connection for one; the refusal is what the reader needs to see.
        if self.is_there(conn, name).await.unwrap_or(false) {
            Ok(false)
        } else {
            Err(sql(self.unmade)(refused))
        }
    }
}
