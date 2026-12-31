//! The routes of the auth domain, one module for each part of the `/auth` tree, setup and tokens.

pub mod account;
pub mod email;
pub mod identities;
pub mod methods;
pub mod provider_settings;
pub mod providers;
pub mod refresh;
pub mod setup;
pub mod sign_in;
#[cfg(test)]
mod support;
pub mod tokens;
