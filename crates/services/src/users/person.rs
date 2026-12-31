//! A new person, as `create` and an invite store them, and the whole account of one who exists.

use headla_core::{check_person_name, ApiResult, User};
use headla_db::UserRepository;

/// The whole account of the person `id` (none: there is no such person), for a rule that proves who someone is: a sign-in, a session, a
/// second factor. It is never an answer: what a caller may read of a person comes from `UserService` (issue #1142), and
/// `crates/arch/tests/people_records.rs` names the files that may call this.
pub(crate) async fn account_of(users: &dyn UserRepository, id: &str) -> ApiResult<Option<User>> {
    users.get(id).await
}

/// The first and the last name of a new person as they are stored; one that is too long is refused (issue #1883).
pub(super) fn checked_names(first: &str, last: &str) -> ApiResult<(String, String)> {
    Ok((
        check_person_name("first_name", first)?,
        check_person_name("last_name", last)?,
    ))
}

/// A new person under a new key: their address, their first and last name (as `checked_names` gives them), the hash of their password and their
/// status.
pub(crate) fn person(
    email: String,
    (first_name, last_name): (String, String),
    password_hash: String,
    status: &str,
) -> User {
    User {
        id: headla_core::Key::random().to_string(),
        email,
        first_name,
        last_name,
        password_hash,
        status: status.into(),
        ..Default::default()
    }
}
