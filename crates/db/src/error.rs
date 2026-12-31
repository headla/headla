//! Storage errors: setup failures (`DbError`) and turning SQL errors into API errors.

use headla_core::error::{no_item_to_link, UNDONE_BY_ANOTHER};
use headla_core::{reason, ApiError, FieldError};
use sqlx::error::DatabaseError;

/// Setting up storage failed.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("DATABASE_URL is not valid: {0}")]
    BadUrl(String),
    #[error("schema name \"{0}\" is not allowed: use a lowercase letter first, then lowercase letters, digits or _, at most {max} characters (PostgreSQL keeps no more of a name: a project made with a longer one is in the schema with the first {max})", max = headla_core::model::MAX_KEY_LEN)]
    BadSchema(String),
    #[error("database name \"{0}\" is not allowed")]
    BadDatabase(String),
    #[error("timed out connecting to PostgreSQL")]
    Timeout,
    #[error("could not connect to PostgreSQL at {url}: {source}")]
    Connect { url: String, source: sqlx::Error },
    #[error("database migration failed: {0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("the database user {user} may not use roles that Headla needs and that this PostgreSQL server already has; a superuser has to run: GRANT {roles} TO {user} WITH ADMIN OPTION, SET TRUE")]
    RolesNotHeld { user: String, roles: String },
    #[error("{what}: {source}")]
    Sql {
        what: &'static str,
        source: sqlx::Error,
    },
}

/// Wrap an SQL error from setup work with what was being done.
pub(crate) fn sql(what: &'static str) -> impl FnOnce(sqlx::Error) -> DbError {
    move |source| DbError::Sql { what, source }
}

/// `Key (field)=(value)` from a constraint error's detail.
fn key_of(detail: &str) -> (String, String) {
    let field = detail
        .split_once("Key (")
        .and_then(|(_, r)| r.split_once(")=("))
        .map(|(f, _)| f.to_string());
    let value = detail
        .split_once(")=(")
        .and_then(|(_, r)| r.split_once(')'))
        .map(|(v, _)| v.to_string());
    (field.unwrap_or_default(), value.unwrap_or_default())
}

/// A foreign key that a write breaks. What PostgreSQL says of the constraint is for the log: `detail` is empty when the role of the caller
/// may not know which key was wrong.
fn foreign_key(detail: &str) -> ApiError {
    // A delete that a `RESTRICT` rule refuses: the item is still linked from another table.
    if let Some((_, from)) = detail.split_once("is still referenced from table \"") {
        let from = from.trim_end_matches("\".");
        return ApiError::conflict(format!(
            "This item can't be deleted: it is still linked from \"{from}\"."
        ));
    }
    let (field, value) = key_of(detail);
    let rel = detail
        .rsplit_once("table \"")
        .map(|(_, r)| r.trim_end_matches("\".").to_string())
        .unwrap_or_default();
    if rel.is_empty() || field.is_empty() {
        ApiError::InvalidForeignKey("A link points to an item that does not exist.".into())
    } else if rel == headla_core::users::link::TABLE {
        // A field that points at the users (issue #393): said in words for people, without the name of a system table.
        ApiError::InvalidForeignKey(format!(
            "Invalid value \"{value}\" for field \"{field}\": no person has that id."
        ))
    } else {
        ApiError::UnknownReference(FieldError::new(field, no_item_to_link(value, &rel)))
    }
}

/// A value that has to be unique is taken. A single column is named in `errors`; a unique pair of columns has no one field to name.
fn duplicate(table: &str, key: &str) -> ApiError {
    if key.is_empty() {
        return ApiError::not_unique(
            "This item can't be saved: a value that has to be unique is taken.",
        );
    }
    let key = key.trim_matches('"');
    let message = format!("Value for field \"{key}\" in collection \"{table}\" has to be unique.");
    if !key.contains([',', ' ']) {
        ApiError::duplicate(key, message)
    } else {
        ApiError::not_unique(message)
    }
}

/// `said`, with the constraint that refused the write kept for the log when `detail` names no key: PostgreSQL leaves the key out for a role
/// that may not read the column or whose rows a policy decides, so the answer can't name a field either (issue #1428).
fn with_constraint(said: ApiError, detail: &str, constraint: Option<&str>) -> ApiError {
    let nameless = matches!(said, ApiError::NotUnique(_)) && key_of(detail).0.is_empty();
    match constraint {
        Some(name) if nameless => ApiError::Unseen {
            shown: Box::new(said),
            reason: format!("The constraint \"{name}\" refused a value."),
            gone: false,
        },
        _ => said,
    }
}

/// A column that may not be empty was left empty.
fn required(column: &str) -> ApiError {
    if column.is_empty() {
        ApiError::failed_validation("A required value is missing.")
    } else {
        ApiError::field_because(
            column,
            format!("Field \"{column}\" is required."),
            reason::REQUIRED,
        )
    }
}

/// Whether `e` says that a table is not there (`undefined_table`).
pub(crate) fn no_such_table(e: &sqlx::Error) -> bool {
    let code = e.as_database_error().and_then(|d| d.code());
    code.is_some_and(|c| c == "42P01")
}

/// Whether the SQLSTATE `code` says that the connection is lost: PostgreSQL shuts down, starts up or ended the connection (`57P01` to
/// `57P03`), or a connection exception (class 08). `08P01` (`protocol_violation`) is of that class, but it answers a message that this
/// program formed wrongly, such as one with a wrong number of parameters: trying again does not help (issue #1678).
fn connection_lost(code: &str) -> bool {
    let ended = matches!(code, "57P01" | "57P02" | "57P03");
    ended || (code.starts_with("08") && code != "08P01")
}

/// Whether the SQLSTATE `code` says that PostgreSQL has no room for a request now (class 53: no free connection, no memory, a full disk).
/// `53400` (`configuration_limit_exceeded`) is of that class, but it is a limit that the same request reaches again (issue #1856).
fn out_of_room(code: &str) -> bool {
    code.starts_with("53") && code != "53400"
}

/// An error PostgreSQL reported, by SQLSTATE.
fn from_postgres(d: &dyn DatabaseError, write: bool) -> ApiError {
    let code = d.code().map(|c| c.to_string()).unwrap_or_default();
    let pg = d.try_downcast_ref::<sqlx::postgres::PgDatabaseError>();
    let detail = pg.and_then(|p| p.detail()).unwrap_or("").to_string();
    let table = pg.and_then(|p| p.table()).unwrap_or("").to_string();
    let constraint = pg.and_then(|p| p.constraint());
    match code.as_str() {
        "23505" => with_constraint(duplicate(&table, &key_of(&detail).0), &detail, constraint),
        "23503" => {
            tracing::debug!(error = %d.message(), "a foreign key refused a write");
            let said = foreign_key(&detail);
            if matches!(said, ApiError::InvalidForeignKey(_)) {
                // The answer has no entry for a field here, so the log says which link it was (issue #1428).
                tracing::warn!(constraint, "a link to nothing was refused");
            }
            said
        }
        "42501" => ApiError::ForbiddenBecause("Not allowed by the row policies.".to_string()),
        "23502" => required(pg.and_then(|p| p.column()).unwrap_or("")),
        "42P07" => ApiError::not_unique("A table with that name already exists."),
        // `query_canceled` and `lock_not_available`: the time limits of a request (see `request_time`).
        "57014" | "55P03" => {
            tracing::warn!("a database query was ended: it took too long");
            ApiError::TookTooLong
        }
        c if connection_lost(c) => {
            tracing::warn!(error = %d.message(), "the database ended the connection");
            ApiError::Unavailable("The database can't be reached right now.".into())
        }
        c if out_of_room(c) => {
            tracing::warn!(error = %d.message(), "the database has no room for a request");
            ApiError::Unavailable("The database can't be reached right now.".into())
        }
        // Two requests that change the same items in another order wait for each other; PostgreSQL ends one of them, which has changed nothing.
        "40P01" => ApiError::conflict(UNDONE_BY_ANOTHER),
        // What PostgreSQL says is for the log, not for the client.
        c if c.starts_with("22") || c == "42883" || c == "42804" => {
            if write {
                ApiError::failed_validation("A value has the wrong type or format.")
            } else {
                ApiError::invalid_query("A value in the query has the wrong type or format.")
            }
        }
        _ => ApiError::internal(format!("Database error: {}", d.message())),
    }
}

/// Translate a database error into an API error (`write` = the statement changed data).
pub fn db_err(e: sqlx::Error, write: bool) -> ApiError {
    match &e {
        sqlx::Error::Database(d) => from_postgres(d.as_ref(), write),
        sqlx::Error::PoolTimedOut | sqlx::Error::Io(_) | sqlx::Error::PoolClosed => {
            ApiError::Unavailable("The database can't be reached right now.".into())
        }
        other => ApiError::internal(format!("Database error: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_link_is_said_without_the_text_of_the_database() {
        let known = "Key (author)=(7) is not present in table \"authors\".";
        assert_eq!(
            foreign_key(known),
            ApiError::UnknownReference(FieldError::new(
                "author",
                "There is no item 7 in \"authors\" to link."
            ))
        );
        // PostgreSQL gives no detail to a role that may not read the other table; a detail that names one part only is no use either.
        for detail in [
            "",
            "Key (author)=(7) is gone.",
            "It is not in table \"authors\".",
        ] {
            let said = foreign_key(detail);
            assert_eq!((said.code(), said.status()), ("UNKNOWN_REFERENCE", 400));
            assert_eq!(
                said.public_message(),
                "A link points to an item that does not exist."
            );
        }
    }

    // The closest test is `a_broken_link_is_said_without_the_text_of_the_database`, about the answer; this one is about what the log gets.
    #[test]
    fn a_refusal_without_a_key_keeps_the_constraint_for_the_log() {
        let said = duplicate("posts", "");
        let told = with_constraint(said.clone(), "", Some("posts_code_key"));
        let kept = "The constraint \"posts_code_key\" refused a value.";
        assert_eq!(told.unseen_reason(), Some(kept));
        assert_eq!(
            (told.code(), told.public_message()),
            (said.code(), said.public_message())
        );
        assert_eq!(with_constraint(said.clone(), "", None), said);
        let pair = "Key (a, b)=(1, 2) already exists.";
        for (said, detail) in [(duplicate("posts", "a, b"), pair), (foreign_key(""), "")] {
            assert_eq!(with_constraint(said.clone(), detail, Some("c")), said);
        }
        assert!(
            matches!(duplicate("posts", "a, b"), ApiError::NotUnique(m) if m.contains("\"a, b\""))
        );
        assert_eq!(duplicate("posts", "a").field_errors()[0].field, "a");
    }

    // The closest test is `constraint_details_are_read`, about the errors of the driver; these are codes PostgreSQL sends (issue #1631).
    #[test]
    fn the_codes_of_a_lost_connection_are_known_and_no_others() {
        for lost in ["57P01", "57P02", "57P03", "08000", "08006"] {
            assert!(connection_lost(lost), "{lost}");
        }
        for other in ["57014", "57P04", "42P01", "40P01", "22008", "08P01", ""] {
            assert!(!connection_lost(other), "{other}");
        }
    }

    // The closest test is the one above. It cannot be extended: these codes come while the connection is there (issue #1856).
    #[test]
    fn the_codes_of_a_database_without_room_are_known_and_no_others() {
        for full in ["53000", "53100", "53200", "53300"] {
            assert!(out_of_room(full), "{full}");
        }
        for other in ["53400", "54000", "57P01", "23505", ""] {
            assert!(!out_of_room(other), "{other}");
        }
    }

    #[test]
    fn constraint_details_are_read() {
        let (f, v) = key_of("Key (slug)=(getting-started) already exists.");
        assert_eq!((f.as_str(), v.as_str()), ("slug", "getting-started"));
        assert!(matches!(
            db_err(sqlx::Error::PoolTimedOut, false),
            ApiError::Unavailable(_)
        ));
        assert!(matches!(
            db_err(sqlx::Error::RowNotFound, false),
            ApiError::Internal(_)
        ));
    }
}
