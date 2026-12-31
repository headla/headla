//! Since issue #576 every signed-in person and API token also holds the public role's grants. A test about what one role alone
//! may do takes those grants away first, so only the role decides.

use crate::Env;
use headla_core::{Caller, ANON_ROLE};

impl Env {
    /// Remove every grant of the public role, as `admin`.
    pub async fn without_public_grants(&self, admin: &Caller) -> Result<(), String> {
        let roles = &self.services.roles;
        let all = roles.grants(admin).await.map_err(|e| e.to_string())?;
        for g in all.iter().filter(|g| g.role_id == ANON_ROLE) {
            roles
                .delete_grant(g.id, admin)
                .await
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
