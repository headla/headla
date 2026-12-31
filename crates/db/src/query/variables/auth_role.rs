//! The SQL of `auth.role`: the word `authenticated` for a signed-in person, `anon` for any other caller, from the claims of the
//! request. It is no id, so it fits text only (issue #1288).

crate::query::variables::variable_sql!(AuthRole: "auth.role", 20, "auth.role()", "text");
