//! The text of the functions of the `auth` schema, which row policies call, and what each of them takes and returns.

use headla_core::ANON_ROLE;

/// The text that writes the functions; `{PUBLIC_ROLE}` stands for the public role's id (see `auth_functions`).
///
/// `auth.day_start` is the first moment of a day in the project's zone. Where the clock goes back from 01:00 to 00:00 (Havana, the
/// Azores) a day has two midnights an hour apart and PostgreSQL reads 00:00 as the later one, so the one before it counts when the
/// clock shows midnight there too (issue #1166). It runs for each row of a scan, and as `plpgsql` it takes a third of the time it takes
/// as `sql`, which PostgreSQL cannot inline here.
const AUTH_FUNCTIONS: &str = r#"
CREATE SCHEMA IF NOT EXISTS auth;

CREATE OR REPLACE FUNCTION auth.claims() RETURNS jsonb
LANGUAGE sql STABLE AS $f$
    SELECT coalesce(nullif(current_setting('request.jwt.claims', true), ''), '{}')::jsonb
$f$;

CREATE OR REPLACE FUNCTION auth.uid() RETURNS text
LANGUAGE sql STABLE AS $f$
    SELECT nullif(auth.claims() ->> 'sub', '')
$f$;

CREATE OR REPLACE FUNCTION auth.role() RETURNS text
LANGUAGE sql STABLE AS $f$
    SELECT coalesce(auth.claims() ->> 'role', 'anon')
$f$;

CREATE OR REPLACE FUNCTION auth.roles() RETURNS text[]
LANGUAGE sql STABLE AS $f$
    SELECT coalesce(
        (SELECT array_agg(r) FROM jsonb_array_elements_text(auth.claims() -> 'roles') AS r),
        ARRAY['{PUBLIC_ROLE}']::text[])
$f$;

CREATE OR REPLACE FUNCTION auth.read_roles() RETURNS text[]
LANGUAGE sql STABLE AS $f$
    SELECT coalesce(
        (SELECT array_agg(r) FROM jsonb_array_elements_text(auth.claims() -> 'read_roles') AS r),
        auth.roles())
$f$;

CREATE OR REPLACE FUNCTION auth.me(field text) RETURNS text
LANGUAGE sql STABLE AS $f$
    SELECT nullif(auth.claims() -> 'me' ->> field, '')
$f$;

CREATE OR REPLACE FUNCTION auth.time_zone() RETURNS text
LANGUAGE sql STABLE AS $f$
    SELECT coalesce(nullif(auth.claims() ->> 'tz', ''), 'UTC')
$f$;

CREATE OR REPLACE FUNCTION auth.day_start(day date) RETURNS timestamptz
LANGUAGE plpgsql STABLE AS $f$
DECLARE
    zone text := auth.time_zone();
    midnight timestamptz := day::timestamp AT TIME ZONE zone;
    earlier timestamptz := midnight - interval '1 hour';
BEGIN
    RETURN CASE WHEN earlier AT TIME ZONE zone = day::timestamp THEN earlier ELSE midnight END;
END
$f$;

CREATE OR REPLACE FUNCTION auth.today() RETURNS timestamptz
LANGUAGE sql STABLE AS $f$
    SELECT auth.day_start((now() AT TIME ZONE auth.time_zone())::date)
$f$;
"#;

/// `AUTH_FUNCTIONS` with the public role's id: a request without a `roles` claim is the public role, so a compiled
/// `'<public role id>' = ANY (auth.read_roles())` policy matches it (issue #767). The id is a fixed UUID, never input.
pub(super) fn auth_functions() -> String {
    AUTH_FUNCTIONS.replace("{PUBLIC_ROLE}", ANON_ROLE)
}

/// The functions that `AUTH_FUNCTIONS` writes: a start writes them all again when one of them is missing.
pub(super) const AUTH_FUNCTION_NAMES: [&str; 9] = [
    "claims",
    "uid",
    "role",
    "roles",
    "read_roles",
    "me",
    "time_zone",
    "day_start",
    "today",
];

/// What each function of `AUTH_FUNCTION_NAMES` takes, in the same order, as `pg_get_function_arguments` writes it.
pub(super) const AUTH_FUNCTION_ARGUMENTS: [&str; 9] =
    ["", "", "", "", "", "field text", "", "day date", ""];

/// The return type of each function of `AUTH_FUNCTION_NAMES`, in the same order.
pub(super) const AUTH_FUNCTION_RETURNS: [&str; 9] = [
    "jsonb",
    "text",
    "text",
    "text[]",
    "text[]",
    "text",
    "text",
    "timestamptz",
    "timestamptz",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_the_functions_the_text_writes() {
        let written = AUTH_FUNCTIONS.matches("CREATE OR REPLACE FUNCTION").count();
        assert_eq!(written, AUTH_FUNCTION_NAMES.len());
        let shapes = AUTH_FUNCTION_ARGUMENTS.iter().zip(AUTH_FUNCTION_RETURNS);
        for (name, (takes, returns)) in AUTH_FUNCTION_NAMES.iter().zip(shapes) {
            let head =
                format!("CREATE OR REPLACE FUNCTION auth.{name}({takes}) RETURNS {returns}\n");
            assert!(AUTH_FUNCTIONS.contains(&head), "{head}");
        }
        // Issue #767: the written text falls back to the public role's id, with no stand-in left.
        let text = auth_functions();
        assert!(text.contains(&format!("ARRAY['{ANON_ROLE}']::text[]")));
        assert!(!text.contains("{PUBLIC_ROLE}") && !text.contains("'anon']"));
    }
}
