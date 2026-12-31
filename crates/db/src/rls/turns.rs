//! The changes of the tables, the grants and the row policies of one process take turns before they take a connection (issue #1680; OWASP ASVS
//! 5.0.0 V15.4.4). In the database they wait for each other too (`one_rebuild`), which orders the processes, but there each one that waits holds
//! a connection: a few changes behind a rebuild that waits for a table in use would hold all of them.
//!
//! The order is: the turn, a connection, the lock in the database, then the tables. Whoever has the turn ends the transaction before it asks
//! for another one or for a rebuild ([`Db::sync_policies`]): the rebuild waits for the lock that the transaction holds, and a second turn for
//! the first one, so both would wait for ever. A rebuild takes no turn, so a change that has it can wait for a rebuild.

use super::apply::one_rebuild;
use crate::request_time::in_limit;
use crate::{ChangeTx, Db};
use headla_core::ApiResult;
use std::sync::Arc;
use tokio::sync::{Mutex, OwnedMutexGuard};

/// The turn of one project; every clone shares it. It is given in the order in which it was asked for.
#[derive(Clone, Debug, Default)]
pub struct Turns(Arc<Mutex<()>>);

/// The turn, until it is dropped: a [`ChangeTx`] does so when PostgreSQL has ended its transaction.
pub(crate) type Turn = OwnedMutexGuard<()>;

impl Db {
    /// A transaction that changes tables, grants or row policies, begun when its turn comes. Every such write uses it: the turn is the
    /// first thing each of them takes, so no two wait for each other, and a rename, which reads the row policies, waits for the table and
    /// then writes them, never puts an older condition back (issue #501).
    ///
    /// In a request the wait for the turn has the time limit of a statement, and so has the wait for the other processes after it.
    pub(crate) async fn begin_in_turn(&self) -> ApiResult<ChangeTx> {
        let turn = in_limit(self.request_limit, self.turns.0.clone().lock_owned()).await?;
        // The transaction has the turn from here on, so a caller that goes away while it waits for the lock leaves the turn taken.
        let mut tx = ChangeTx::in_turn(self.begin().await?, turn);
        one_rebuild(&mut tx).await?;
        Ok(tx)
    }
}
