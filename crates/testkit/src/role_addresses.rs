//! The address list (issue #1173) and the base (issue #1096) of a role in a test environment. Requests set both (issues #1272 and
//! #1198); they are planted with SQL, so a test can also have a list or a base the API refuses.

use crate::Env;

impl Env {
    /// The role with the key `role` may be used only from `network`. The offline services read it at once.
    pub async fn limit_role(&self, role: &str, network: &str) -> Result<(), String> {
        let set = "UPDATE headla_roles SET ip_allow = ARRAY[$1] WHERE key = $2";
        self.plant(set, network, role).await
    }

    /// The role with the key `role` is based on the role with the key `base`. The offline services read it at once.
    pub async fn base_role(&self, role: &str, base: &str) -> Result<(), String> {
        let set = "UPDATE headla_roles SET based_on = (SELECT id FROM headla_roles WHERE key = $1) WHERE key = $2";
        self.plant(set, base, role).await
    }

    /// Run `sql` with `value` for the role with the key `role`, which has to be there.
    async fn plant(&self, sql: &'static str, value: &str, role: &str) -> Result<(), String> {
        let done = sqlx::query(sql)
            .bind(value)
            .bind(role)
            .execute(&self.db.pool)
            .await
            .map_err(|e| e.to_string())?;
        match done.rows_affected() {
            1 => Ok(()),
            n => Err(format!("{n} roles have the key \"{role}\"")),
        }
    }
}
