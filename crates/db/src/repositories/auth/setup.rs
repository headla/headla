//! The setup repository: is the project still empty, the one transaction that creates its first superuser, and the
//! built-in Administrator role, the only place that writes the superuser flag of a role (issue #508).

use crate::repositories::users::raise;
use crate::{commit, db_err, Db};
use async_trait::async_trait;
use headla_core::*;

/// Held while setup runs, so two requests can't both create a first superuser.
const SETUP_LOCK: i64 = 0x4845_4144;

const SUPERUSER_EXISTS: &str = "SELECT EXISTS (SELECT 1 FROM headla_users u
     JOIN headla_user_roles ur ON ur.user_id = u.id
     JOIN headla_roles r ON r.id = ur.role_id
     WHERE u.status = 'active' AND r.is_superuser)";

/// The built-in Administrator role, made a superuser; a role that holds its key already becomes it.
const ADMINISTRATOR: &str = "INSERT INTO headla_roles (id, key, name, description, is_superuser)
     VALUES ($1, $2, $3, $4, true)
     ON CONFLICT (key) DO UPDATE SET is_superuser = true
     RETURNING id";

/// A role that holds the Administrator key but is not a superuser gives the key up while another role is a superuser,
/// so that role can take it (below).
const FREE_KEY: &str = "UPDATE headla_roles SET key = NULL
     WHERE key = $1 AND NOT is_superuser AND EXISTS (SELECT 1 FROM headla_roles WHERE is_superuser)";

/// With no role holding the Administrator key, the superuser role with the most active people takes it: an earlier
/// build let the key be removed, or gave the superuser flag only to a role made one with the old switch.
const TAKE_KEY: &str = "UPDATE headla_roles SET key = $1 WHERE id = (
     SELECT r.id FROM headla_roles r
     WHERE r.is_superuser AND NOT EXISTS (SELECT 1 FROM headla_roles WHERE key = $1)
     ORDER BY (SELECT count(*) FROM headla_user_roles ur JOIN headla_users u ON u.id = ur.user_id
               WHERE ur.role_id = r.id AND u.status = 'active') DESC, r.id
     LIMIT 1)";

/// The people of every other superuser role join the Administrator role, so nobody who was an administrator stops
/// being one, and an active administrator is left (issue #508). It gives the people who joined: their token versions
/// are raised in the same transaction, so their sessions end with the change of their roles (issue #747).
const JOIN_ADMINISTRATOR: &str = "INSERT INTO headla_user_roles (user_id, role_id)
     SELECT DISTINCT ur.user_id, a.id FROM headla_user_roles ur
     JOIN headla_roles r ON r.id = ur.role_id
     JOIN headla_roles a ON a.key = $1 AND a.is_superuser
     WHERE r.is_superuser AND r.id <> a.id
     ON CONFLICT DO NOTHING
     RETURNING user_id";

/// Every role but the built-in Administrator role loses the superuser flag. An earlier build let any role be made a
/// superuser with a switch; the migrations of a project run once, so this step runs each time Headla starts.
const ONLY_ADMINISTRATOR: &str = "UPDATE headla_roles SET is_superuser = false
     WHERE is_superuser AND key IS DISTINCT FROM $1";

/// Keep the superuser flag to the built-in Administrator role (on every start, after the migrations), in one
/// transaction that never leaves fewer administrators than it found: the role holding the key, or else the superuser
/// role with the most active people, stays the superuser, and the people of the other superuser roles join it.
pub(crate) async fn only_administrator(conn: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    use sqlx::Connection;
    let mut tx = conn.begin().await?;
    for step in [FREE_KEY, TAKE_KEY] {
        sqlx::query(step)
            .bind(ADMINISTRATOR_KEY)
            .execute(&mut *tx)
            .await?;
    }
    let joined: Vec<String> = sqlx::query_scalar(JOIN_ADMINISTRATOR)
        .bind(ADMINISTRATOR_KEY)
        .fetch_all(&mut *tx)
        .await?;
    raise::raise_on(&mut tx, &joined).await?;
    sqlx::query(ONLY_ADMINISTRATOR)
        .bind(ADMINISTRATOR_KEY)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

async fn administrator(tx: &mut crate::Tx, admin: &Role) -> ApiResult<String> {
    sqlx::query_scalar(ADMINISTRATOR)
        .bind(&admin.id)
        .bind(admin.key.as_deref())
        .bind(&admin.name)
        .bind(&admin.description)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))
}

#[async_trait]
pub trait SetupRepository: Send + Sync {
    /// True while no active superuser exists.
    async fn needs_setup(&self) -> ApiResult<bool>;
    /// Name the project and create the Administrator role (`admin`, keyed `administrator`) with `user` as its
    /// first member, in one transaction, and store the leaked-password check switch `check_breached`.
    /// Ok(false) when a superuser exists already.
    async fn complete(
        &self,
        project_name: &str,
        user: &User,
        admin: &Role,
        check_breached: bool,
        audit: Audit,
    ) -> ApiResult<bool>;
    /// Make the built-in Administrator role `admin` (the demo content names its id), with no member yet.
    async fn administrator(&self, admin: &Role, audit: Audit) -> ApiResult<()>;
}

#[derive(Debug)]
pub struct PgSetupRepository {
    pub db: Db,
}

#[async_trait]
impl SetupRepository for PgSetupRepository {
    async fn needs_setup(&self) -> ApiResult<bool> {
        sqlx::query_scalar::<_, bool>(SUPERUSER_EXISTS)
            .fetch_one(&self.db.pool)
            .await
            .map(|exists| !exists)
            .map_err(|e| db_err(e, false))
    }

    async fn complete(
        &self,
        project_name: &str,
        user: &User,
        admin: &Role,
        check_breached: bool,
        audit: Audit,
    ) -> ApiResult<bool> {
        let mut tx = self.db.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(SETUP_LOCK)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        let exists: bool = sqlx::query_scalar(SUPERUSER_EXISTS)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        if exists {
            return Ok(false);
        }
        let role_id = administrator(&mut tx, admin).await?;
        sqlx::query("INSERT INTO headla_users (id, email, password_hash, status) VALUES ($1, $2, $3, 'active')")
            .bind(&user.id)
            .bind(&user.email)
            .bind(&user.password_hash)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        sqlx::query("INSERT INTO headla_user_roles (user_id, role_id) VALUES ($1, $2)")
            .bind(&user.id)
            .bind(&role_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        // `seeded` also closes the door on demo content: a real project never gets it.
        sqlx::query("UPDATE headla_settings SET project_name = $1, check_breached_passwords = $2, seeded = true WHERE id = 1")
            .bind(project_name)
            .bind(check_breached)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        commit(tx, &audit).await?;
        Ok(true)
    }

    async fn administrator(&self, admin: &Role, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        administrator(&mut tx, admin).await?;
        commit(tx, &audit).await
    }
}
