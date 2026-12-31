//! Headla's shared vocabulary: data types, the API error, item queries and
//! input validation. No database, no network and no async runtime, so the web
//! admin can use it too (with default features off). The code is grouped by domain (the folders of
//! `ARCHITECTURE.md`, plus `error`, `net` and `time`, the vocabulary every domain shares); the names most
//! callers use are re-exported here.

// The name every other crate uses, here too: the merge gate answers one error in all crates (`.cargo/mutants.toml`, issue #1149).
extern crate self as headla_core;

pub mod access;
pub mod activity;
pub mod auth;
pub mod automations;
pub mod error;
pub mod files;
pub mod i18n;
pub mod items;
pub mod jobs;
pub mod mail;
pub mod model;
pub mod net;
pub mod presentation;
pub mod registry;
pub mod search;
pub mod settings;
pub mod system;
pub mod time;
pub mod users;

pub use access::*;
// Two domains have a `resources` and two have `events`: the plain names are the collecting modules.
pub use access::resources;
pub use activity::audit::{Audit, ACTIONS};
pub use activity::log;
pub use activity::sent::{is_request_id, kept_agent, kept_request_id};
pub use auth::account_lock::*;
pub use auth::api_tokens::*;
pub use auth::common_passwords::{is_common, is_patterned};
pub use auth::password_policy::*;
pub use auth::ratelimit::*;
pub use auth::session_settings::*;
pub use auth::user_agent::device_name;
pub use automations::*;
pub use error::{reason, ApiError, ApiResult, FieldError, Said, CODES};
pub use items::*;
pub use jobs::events;
pub use jobs::*;
pub use mail::settings::*;
pub use model::*;
pub use net::origins::AllowedOrigins;
pub use net::proxies::{ProxyHeader, Reported, TrustedProxies};
pub use net::transport;
pub use presentation::{
    check_field, check_value, check_value_with, is_hex_color, CleanEnv, ControlSpec, FormatSpec,
    Place, Width, LANGUAGES, LINK_PREFIXES, PALETTE,
};
pub use registry::{Entry, Registry};
pub use settings::*;
pub use system::demo::{self, DemoAccount, DemoPasswords};
pub use users::*;

#[cfg(test)]
mod debug_tests;
