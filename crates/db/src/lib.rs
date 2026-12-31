//! PostgreSQL storage: one repository per resource, the migrations and
//! row-level security. Repositories run SQL only; services decide who may do
//! what and keep the cache fresh.
//!
//! Values are always bound parameters. Queries and table DDL are built with
//! sea-query; the few statements sea-query can't express (roles, grants,
//! policies, schemas, databases) live in [`ddl`] and only take quoted names.

mod account;
mod address;
pub mod ddl;
mod error;
mod migrate;
mod pool;
pub mod query;
pub mod repositories;
mod request_time;
mod reset;
pub mod rls;
mod shared;
mod tx;
mod visitors;

pub use account::Account;
pub use address::target;
pub use error::{db_err, DbError};
pub use pool::{
    connect_options, redact, DbConfig, Project, SetupGuard, DEFAULT_DATABASE_URL, POOL_SIZE,
};
pub use repositories::*;
pub use request_time::{at_own_pace, in_long_read, in_request, in_time, keep_time, REQUEST_LIMIT};
pub use reset::{ensure_database, reset_database, reset_project};
pub use tx::{commit, commit_all, log_only, ChangeTx, Tx};
pub use visitors::{
    caller_is, for_caller, for_same_caller, Pools, Whose, SIGN_IN_POOL_SIZE, VISITOR_LIMIT,
    VISITOR_POOL_SIZE,
};

/// The connections to one PostgreSQL schema.
#[derive(Clone, Debug)]
pub struct Db {
    /// Used like one pool; a caller who is not signed in gets connections of their own from it.
    pub pool: Pools,
    /// The schema in use when it is not the server default.
    pub pg_schema: Option<String>,
    /// The rebuilds of the row-level security policies of this project, which share their work.
    pub rebuilds: rls::Rebuilds,
    /// The turn of the changes of the tables and the permissions, which they wait for without a connection.
    pub turns: rls::Turns,
    /// How long a request waits for such a turn (`DbConfig::request_limit`, the limit of its statements).
    pub request_limit: std::time::Duration,
}

#[cfg(test)]
mod debug_tests;
