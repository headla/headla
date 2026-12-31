//! Another start of the project of a test environment, as after an update of Headla: what a start repairs or tells can be tested.

use crate::{dump, Env};
use headla_db::Db;

impl Env {
    /// Start the project again beside this environment, and let go of the connections of that start.
    pub async fn start_again(&self) -> Result<(), String> {
        let started = Db::connect(&dump::env_config(&self.schema)).await;
        let (again, _, guard) = started.map_err(|e| e.to_string())?;
        guard.release().await;
        again.pool.close().await;
        Ok(())
    }
}
