//! The features of the admin, one folder per domain (`ARCHITECTURE.md`, "Where code goes"): its pages, its
//! calls of the API and what only it needs. A feature uses another only through the other's `mod.rs`.

pub mod access;
pub mod activity;
pub mod auth;
pub mod automations;
pub mod files;
pub mod gallery;
pub mod items;
pub mod jobs;
pub mod model;
pub mod not_found;
pub mod search;
pub mod settings;
pub mod users;
