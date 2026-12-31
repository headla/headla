//! A field that points at the users (issue #393): a uuid field whose related collection is `users`, the people who can sign in.
//! It is drawn with the user picker and shown by the person's name unless the field chooses another control or format, and the
//! database keeps the link (`headla-db` `repositories/users/link.rs`), so only the id of a person is saved in it. No other field
//! that is not a relation names a related collection.

use crate::error::{ApiError, ApiResult};
use crate::model::{types, Field};
use crate::presentation::{controls, formats};
use crate::presentation::{ControlSpec, FormatSpec};

/// The name a field gives as its related collection to point at the users.
pub const USERS: &str = "users";
/// The table of the users, which the link of such a field refers to.
pub const TABLE: &str = "headla_users";

/// Does the field point at the users?
pub fn points_at_users(f: &Field) -> bool {
    f.field_type == types::uuid::TYPE && f.related_collection.as_deref() == Some(USERS)
}

/// The control a field that points at the users gets when none is set: the user picker.
pub fn control_of(f: &Field) -> Option<&'static dyn ControlSpec> {
    points_at_users(f)
        .then(|| controls::shared().get("user"))
        .flatten()
}

/// The format a field that points at the users gets when none is set: the person's name.
pub fn format_of(f: &Field) -> Option<&'static dyn FormatSpec> {
    points_at_users(f)
        .then(|| formats::shared().get("user-name"))
        .flatten()
}

/// A field that is not a relation names a related collection only to point a uuid at the users.
pub fn check(f: &Field) -> ApiResult<()> {
    match &f.related_collection {
        Some(_) if !f.field_type.is_relation() && !points_at_users(f) => Err(ApiError::invalid_payload(format!(
            "Only a relation points at a collection; a uuid field may point at the people who sign in (\"{USERS}\")."
        ))),
        _ => Ok(()),
    }
}
