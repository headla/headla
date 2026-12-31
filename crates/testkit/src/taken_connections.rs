//! Every database connection of signed-in callers is taken (issue #1978): a test sees then that a request, or a task it starts, takes
//! those of its own caller.

use crate::Env;
use sqlx::pool::PoolConnection;
use sqlx::Postgres;

impl Env {
    /// Take every connection of signed-in callers and of Headla's own work. They are free again when the answer is dropped; until then a
    /// statement that asks for one waits for 5 seconds and fails.
    pub async fn take_connections_of_others(&self) -> Vec<PoolConnection<Postgres>> {
        let others = &self.db.pool.others;
        let mut all = vec![];
        for _ in 0..others.options().get_max_connections() {
            all.push(others.acquire().await.expect("a connection of the others"));
        }
        all
    }
}
