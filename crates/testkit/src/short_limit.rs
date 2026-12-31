//! Services whose requests have a short time limit for each query and share one database connection (issue #1491), so a test sees a
//! query ended and the next request on the same connection; and what makes a query slow beside them.

use crate::wait::{wait_for_lock_waiters, LOCKS};
use crate::{Env, PUBLIC_URL};
use headla_db::{Db, Pools, Repositories, Tx};
use headla_services::auth::breach::NoSource;
use headla_services::Services;
use sqlx::postgres::PgPoolOptions;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

/// A database reached through one connection, whose requests have a short limit for each query.
#[derive(Debug)]
pub struct OneConnection {
    pub db: Db,
}

impl OneConnection {
    /// The process that serves the connection, and the time limit it has outside a transaction.
    pub async fn state(&self) -> (i32, String) {
        sqlx::query_as("SELECT pg_backend_pid(), current_setting('statement_timeout')")
            .fetch_one(&self.db.pool)
            .await
            .expect("the connection answers")
    }
}

impl Env {
    /// The services of this environment (no cache) over one connection, with `limit` for each query of a request.
    pub fn services_with_limit(&self, limit: Duration) -> (Arc<Services>, OneConnection) {
        let pool = headla_db::in_time(PgPoolOptions::new(), limit)
            .max_connections(1)
            .connect_lazy_with((*self.db.pool.connect_options()).clone());
        let db = Db {
            pool: Pools {
                visitors: pool.clone(),
                sign_in: pool.clone(),
                others: pool,
            },
            request_limit: limit,
            ..self.db.clone()
        };
        let repos = Repositories::postgres(&db);
        let services = self.offline_services_over(repos, PUBLIC_URL, Arc::new(NoSource));
        (Arc::new(services), OneConnection { db })
    }

    /// Run `sql` on a connection beside those of the services under test.
    pub async fn beside(&self, sql: &'static str) {
        let done = sqlx::query(sql).execute(&self.db.pool).await;
        done.unwrap_or_else(|e| panic!("{sql}: {e}"));
    }

    /// A transaction that has run `sql` and is still open, so it keeps the locks of `sql`.
    pub async fn open_beside(&self, sql: &'static str) -> Tx {
        let mut tx = self.db.begin().await.expect("a transaction");
        let done = sqlx::query(sql).execute(&mut *tx).await;
        done.unwrap_or_else(|e| panic!("{sql}: {e}"));
        tx
    }

    /// The answer to `request`, whose query waits for a lock of `held` until the database drops the connection it runs on (issue #1631).
    pub async fn dropped<F: Future>(&self, held: &mut Tx, request: F) -> F::Output {
        let drop_it = async {
            for pid in wait_for_lock_waiters(held, 1, LOCKS).await {
                let end = sqlx::query("SELECT pg_terminate_backend($1)").bind(pid);
                let done = end.execute(&self.db.pool).await;
                done.unwrap_or_else(|e| panic!("dropping the connection of {pid}: {e}"));
            }
        };
        tokio::join!(request, drop_it).0
    }
}
