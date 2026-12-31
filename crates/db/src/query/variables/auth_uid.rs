//! The SQL of `auth.uid`: the id of the signed-in person, from the claims of the request.

crate::query::variables::variable_sql!(AuthUid: "auth.uid", 10, "auth.uid()", "text", casts_to: holds_a_uuid);

/// The columns that can hold the id of a person, which is a UUID; a link is one when its keys are UUIDs or text (issue #1288).
fn holds_a_uuid(column: &str) -> bool {
    ["text", "uuid"].contains(&column)
}
