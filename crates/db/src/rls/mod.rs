//! Row-level security in PostgreSQL.
//!
//! * Two non-superuser database roles, `headla_anon` and `headla_authenticated`.
//!   Every item request runs in a transaction with `SET LOCAL ROLE` to one of
//!   them and the caller in `request.jwt.claims` (see `tx.rs`).
//! * `auth.uid()`, `auth.role()`, `auth.roles()` and `auth.me(field)` read those claims, and so do `auth.time_zone()` (the
//!   project's time zone), `auth.day_start(day)` (the first moment of a day in it) and `auth.today()` (that of today). The fields of
//!   the signed-in person and the time zone are added to the claims of every caller (`claims.rs`).
//! * Every collection table has RLS enabled. Its policies are compiled from
//!   `headla_grants` (allow, deny) and `headla_row_policies` (USING / CHECK).
//!   The connection user owns the tables, so system work is not filtered.

mod apply;
mod auth_functions;
mod auth_lock;
mod auth_retry;
pub(crate) mod claims;
mod compile;
mod db_roles;
mod held_roles;
mod rebuilds;
mod turns;

pub use apply::{drop_policies, rebuild, secure_table, secure_table_sql};
pub(crate) use apply::{drop_policies_reading, remake_policies};
pub use auth_lock::SHARE_AUTH_FUNCTIONS;
pub(crate) use auth_retry::{after_failure, pause};
pub use compile::policy_statements;
pub(crate) use db_roles::setup;
pub(crate) use held_roles::{refusal, RETENTION_ROLE};
pub use rebuilds::Rebuilds;
pub(crate) use turns::Turn;
pub use turns::Turns;

use headla_core::{DB_ANON_ROLE, DB_AUTHENTICATED_ROLE};

/// The person a write is recorded under (issue #742): the signed-in person, else the person who made the API token, from the
/// `person` claim. Row policies read `auth.uid()` instead, so a token never counts as the person who made it.
pub(crate) const RECORDED_PERSON: &str = "nullif(auth.claims() ->> 'person', '')";

/// The database roles requests run as.
pub(crate) const REQUEST_ROLES: [&str; 2] = [DB_ANON_ROLE, DB_AUTHENTICATED_ROLE];
