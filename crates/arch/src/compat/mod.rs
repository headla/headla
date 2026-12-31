//! Upgrade safety (issue #241): what a change may do to the API and the database once there is a release.
//!
//! After a release people build on the API and keep data in it, so a change only adds. Four rules are checked by the
//! build and not by memory: the OpenAPI document of the branch against the one of the last release ([`openapi`]); the
//! shape of the answers of the API against the answers of the last release ([`shapes`]); the migrations ([`migrations`]);
//! and the way a change that does break is let through: only in a major version, listed by name, and announced first
//! ([`policy`]). The table of deprecated routes must agree with the document ([`deprecations`]). Everything here is a pure function over text or JSON, so a test can plant a change and see it found.

pub mod deprecations;
pub mod migrations;
pub mod openapi;
pub mod policy;
pub(crate) mod schema;
pub mod shapes;

/// The version of the workspace: the `version = "…"` of `[workspace.package]` in the root manifest.
pub fn workspace_version(manifest: &str) -> String {
    manifest
        .lines()
        .find_map(|l| l.strip_prefix("version = "))
        .map(|v| v.trim().trim_matches('"').to_string())
        .unwrap_or_default()
}
