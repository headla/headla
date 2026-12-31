//! The wire shapes of the API: the typed requests and answers that the server sends and the admin reads (and, later,
//! a Rust client), one module for each domain (`users`, `access`, `activity`, `settings`, `model`, `items`, `auth`, `jobs`, `automations`, `search`, ...).
//! Only serde: no server code, no browser code, so both sides can use it. A shape serialises to the JSON the API has always
//! sent, and each is tested against a recorded answer, so the server and the admin cannot drift apart. `answer` is the envelope
//! every answer has.
//!
//! Writing a shape is `#[derive(Serialize)]`. Reading one is `read::json_read!`, which lists the fields instead of the derive of
//! `Deserialize`: the admin is downloaded by every visitor and the derive writes a large visitor for each struct, while the
//! macro reads a shape with a few calls to shared code (the size of the admin is part of the gate of every change). A shape made
//! with it is a `serde::Deserialize` too, so the server and the tests read it the usual way. The bodies that only the server
//! reads (`auth_body`, a new token, a new setup) still derive `Deserialize`.

pub mod access;
pub mod access_abilities;
pub mod activity;
pub mod answer;
pub mod auth;
pub mod auth_body;
pub mod auth_saved;
pub mod automations;
pub mod files;
pub mod identifier;
pub mod items;
pub mod jobs;
pub mod model;
pub mod model_change;
pub mod model_field;
pub mod model_import;
pub mod model_order;
pub mod model_relation;
pub mod model_rename;
pub mod model_rules;
pub mod nullable;
pub mod problem;
pub mod providers;
pub mod read;
#[cfg(test)]
mod recorded;
mod redacted;
pub mod search;
pub mod settings;
pub mod system;
pub mod tokens;
pub mod users;
pub mod versions;

#[cfg(test)]
mod testing;
