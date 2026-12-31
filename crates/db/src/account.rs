//! The account Headla is connected with, and the rights it has beyond what Headla needs (issue #1504; OWASP ASVS 5.0.0 V13.2.2).

use crate::error::sql;
use crate::{address::reached, Db, DbError};
use headla_core::transport::is_local_host;

/// The PostgreSQL account of `DATABASE_URL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub name: String,
    /// The rights it has and Headla does not need, as PostgreSQL names them; empty for the account of `docs/connections.md`.
    pub needless: Vec<&'static str>,
    /// Whether the database runs on this machine (see `address::reached`).
    pub local: bool,
}

impl Db {
    /// Read the rights of the connected account. The rights of roles it is a member of are not counted.
    pub async fn account(&self) -> Result<Account, DbError> {
        let (name, superuser, bypass): (String, bool, bool) = sqlx::query_as(
            "SELECT rolname::text, rolsuper, rolbypassrls FROM pg_roles WHERE rolname = current_user",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(sql("could not read the rights of the database account"))?;
        let rights = [(superuser, "SUPERUSER"), (bypass, "BYPASSRLS")];
        let needless = rights.into_iter().filter(|(has, _)| *has);
        Ok(Account {
            name,
            needless: needless.map(|(_, right)| right).collect(),
            local: is_local_host(&reached(&self.pool.connect_options())),
        })
    }
}
