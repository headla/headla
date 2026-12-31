//! The error codes the admin compares against are the ones the server sends (issue #438).
//!
//! The closest test is `crates/api/tests/old_keys.rs`, which also checks a fact of the answer between two crates. It cannot be extended:
//! it needs a running app, and this holds two constants equal.

use headla_core::ApiError;
use headla_wire::answer::RESOURCE_NOT_FOUND;

#[test]
fn the_not_found_code_of_the_wire_is_the_one_the_server_sends() {
    assert_eq!(ApiError::NotFound("x".into()).code(), RESOURCE_NOT_FOUND);
}
