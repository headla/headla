//! The SQL of `auth.roles`: the roles of the caller as an array, from the claims of the request.

crate::query::variables::variable_sql!(AuthRoles: "auth.roles", 30, "auth.roles()", "text[]");
