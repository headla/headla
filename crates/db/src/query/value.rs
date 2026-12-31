//! JSON values as typed SQL values (always bound), and the right-hand side of an operator.

use super::pg_type;
use headla_core::items::told;
use headla_core::items::variables::{refusal_of, variable_of, VariableKind};
use headla_core::*;
use sea_query::Expr;
use serde_json::Value;

pub(crate) fn as_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// A whole number as the core reads one, or true and false as 1 and 0.
pub(crate) fn integer(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(*b as i64),
        other => headla_core::items::value::whole_number(other),
    }
}

pub(crate) fn boolean(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => n.as_i64().map(|x| x != 0),
        Value::String(s) => match s.as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// What is wrong with a value that is not `what`: `"x" is not a whole number`.
pub(crate) fn not_a(v: &Value, what: &str) -> String {
    format!("\"{}\" is not {what}", told(&as_text(v)))
}

/// A JSON value as a typed SQL value for a column type (None = SQL NULL).
pub fn typed_value(v: &Value, kind: FieldType) -> Result<Option<Expr>, String> {
    if v.is_null() {
        return Ok(None);
    }
    super::types::of(kind).typed_value(v).map(Some)
}

/// Why a value written to a field has no SQL value: the caller's value does not fit the field, or the server cannot bind a key
/// it holds (a kind of key without its SQL, issue #1047).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    /// The value does not fit the field; each caller words it as its own client error.
    Unfit(String),
    /// A server fault, answered as it is (500) and never shown to the caller as bad input.
    Server(ApiError),
}

impl ValueError {
    /// As an API error: a value that does not fit through `client`, a server fault as it is.
    pub fn or(self, client: impl FnOnce(String) -> ApiError) -> ApiError {
        match self {
            ValueError::Unfit(why) => client(why),
            ValueError::Server(e) => e,
        }
    }
}

/// A JSON value written to field `f` as an SQL value. A link whose column has the type of its target's keys (a UUID or text link,
/// see [`link_column_type`]) is the key, bound as its kind binds it; anything else is the value of the field's type.
pub fn typed_value_of(f: &headla_core::Field, v: &Value) -> Result<Option<Expr>, ValueError> {
    typed_value_in(super::key_kinds::shared(), f, v)
}

/// [`typed_value_of`] with the SQL of the kinds of key in `kinds` (the seam a test uses to bind under a registry that lacks a kind).
fn typed_value_in(
    kinds: &headla_core::Registry<dyn super::key_kinds::KeyKindSql>,
    f: &headla_core::Field,
    v: &Value,
) -> Result<Option<Expr>, ValueError> {
    let kind = f.related_key.unwrap_or_default();
    if link_column_type(f).is_none() || v.is_null() {
        return typed_value(v, f.field_type).map_err(ValueError::Unfit);
    }
    let key = kind
        .key_of(v)
        .ok_or_else(|| ValueError::Unfit(not_a(v, kind.described())))?;
    super::key::key_value_in(kinds, key)
        .map(Some)
        .map_err(ValueError::Server)
}

/// The SQL type of the column of a link that holds the keys of the collection it points at, when the kind of those keys gives
/// one (`uuid`, `text`); None for a field that is no such link, or whose column keeps the type of its field (numbers).
pub(crate) fn link_column_type(f: &headla_core::Field) -> Option<&'static str> {
    let kind = f.related_key?;
    (f.field_type.is_relation() && f.has_column())
        .then(|| super::key_kinds::of(kind).link_type())
        .flatten()
}

/// The SQL type of the column of `f`: the type of its target's keys for a link that has one, else the type of the field.
pub(crate) fn column_type(f: &headla_core::Field) -> &'static str {
    link_column_type(f).unwrap_or_else(|| pg_type(f.field_type))
}

pub(crate) fn list_of(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.clone(),
        Value::String(s) => s
            .split(',')
            .map(|x| Value::String(x.trim().to_string()))
            .collect(),
        other => vec![other.clone()],
    }
}

pub(crate) fn bad(e: String) -> ApiError {
    ApiError::invalid_query(format!("Invalid query: {e}."))
}

/// The one value the variable object `v` (`{"_fn": "<id>"}`) stands for, cast to `column`, the type a filter on `f` compares; None
/// when `v` is no such object. A variable that is a list, an unknown one and a key the variable does not declare are refused, so the object is never
/// bound as text (issue #1134); so is a variable that has no cast to that type or never fits it, which would fail in the database instead.
fn variable_value(v: &Value, f: &Field, column: &'static str) -> ApiResult<Option<Expr>> {
    let Some(variable) = variable_of(v) else {
        return match v.get("_fn") {
            Some(_) => Err(ApiError::invalid_query(refusal_of(v))),
            None => Ok(None),
        };
    };
    if variable.kind() == VariableKind::List {
        return Err(ApiError::invalid_query(format!(
            "{}() is a list; use it with _in or _not_in.",
            variable.id()
        )));
    }
    let value = super::variables::cast_to(variable, v, column)?;
    value.map(Some).ok_or_else(|| {
        ApiError::invalid_query(format!(
            "{}() can't be compared with the values of \"{}\".",
            variable.id(),
            f.field
        ))
    })
}

/// A variable of one value, or a value of the column of `f` (a link to a collection of UUID keys takes a UUID, issue #286), as an
/// element of the list of `_in` holds it. The word "null" is ordinary text here.
pub(crate) fn element(v: &Value, f: &Field) -> ApiResult<Option<Expr>> {
    match variable_value(v, f, column_type(f))? {
        Some(value) => Ok(Some(value)),
        None => typed_value_of(f, v).map_err(|e| e.or(bad)),
    }
}

/// The right-hand side of a text operator on `f`: a variable of one value as text, or the text of the value itself.
pub(crate) fn text_value(v: &Value, f: &Field) -> ApiResult<Expr> {
    Ok(variable_value(v, f, "text")?.unwrap_or_else(|| Expr::val(as_text(v))))
}

/// Right-hand side for field `f`: an [`element`], or no value for the word "null".
pub(crate) fn rhs(v: &Value, f: &Field) -> ApiResult<Option<Expr>> {
    match v {
        Value::String(s) if s == "null" => Ok(None),
        other => element(other, f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::model::id_types::KeyKind;
    use headla_core::model::key_kinds::{number, text, uuid};
    use sea_query::{PostgresQueryBuilder, Query};
    use serde_json::json;

    fn link(t: FieldType, kind: KeyKind) -> Field {
        let mut f = Field::new("author", t);
        f.related_key = Some(kind);
        f
    }

    // The closest test is `each_key_is_bound_as_its_kind_binds_it` in `key.rs`; it binds a key alone, and this is the value a
    // field is written with, which depends on the field: its type, its column and the kind of the linked keys (issue #509).
    #[test]
    fn a_link_to_uuid_keys_is_bound_as_a_uuid_and_other_links_keep_their_type() {
        let sql = |f: &Field, v: Value| {
            typed_value_of(f, &v)
                .map(|e| e.map(|e| Query::select().expr(e).to_string(PostgresQueryBuilder)))
        };
        let u = "0190c0de-0000-7000-8000-000000000001";
        let author = link(FieldType::M2o, uuid::kind());
        let cast = format!("SELECT CAST('{u}' AS uuid)");
        assert_eq!(sql(&author, json!(u)), Ok(Some(cast)));
        assert_eq!(sql(&author, Value::Null), Ok(None));
        assert!(sql(&author, json!(7)).is_err());
        assert_eq!(link_column_type(&author), Some("uuid"));
        assert_eq!(column_type(&author), "uuid");
        assert_eq!(column_type(&link(FieldType::M2o, number::kind())), "bigint");
        // The other side of a relation has no column, so it holds no key.
        assert_eq!(link_column_type(&link(FieldType::O2m, uuid::kind())), None);
        // A link to text keys (issue #509) holds a text key in a `text` column.
        let tag = link(FieldType::M2o, text::kind());
        assert_eq!(sql(&tag, json!("acme")), Ok(Some("SELECT 'acme'".into())));
        assert!(sql(&tag, json!("a b")).is_err());
        assert_eq!(column_type(&tag), "text");
    }

    // Closest test: `a_link_to_uuid_keys_is_bound_as_a_uuid_and_other_links_keep_their_type` above. It cannot be extended: it reads
    // the value a field is written with, where the word "null" is ordinary text; this is the right-hand side of a filter.
    #[test]
    fn the_word_null_in_a_filter_is_no_value_and_other_text_is_bound() {
        let title = Field::new("title", FieldType::Text);
        let sql = |v: Value| {
            rhs(&v, &title)
                .ok()
                .map(|e| e.map(|e| Query::select().expr(e).to_string(PostgresQueryBuilder)))
        };
        assert_eq!(sql(json!("null")), Some(None));
        assert_eq!(sql(json!("nul")), Some(Some("SELECT 'nul'".into())));
    }

    // Closest test: `a_link_to_uuid_keys_is_bound_as_a_uuid_and_other_links_keep_their_type` above. It cannot be extended: it
    // binds through the shared registry, where every kind has its SQL; this binds a link under a registry that lacks the UUID
    // kind, as every caller (a write, a new column's fill, a cursor, a filter) words the error (issue #1047).
    #[test]
    fn a_link_under_a_kind_without_its_sql_is_a_server_fault_not_the_callers() {
        let kinds: headla_core::Registry<dyn super::super::key_kinds::KeyKindSql> =
            headla_core::Registry::new(vec![&super::super::key_kinds::number::ENTRY]);
        let author = link(FieldType::M2o, uuid::kind());
        let callers: [fn(String) -> ApiError; 3] = [
            ApiError::failed_validation,
            ApiError::invalid_payload,
            ApiError::invalid_query,
        ];
        for client in callers {
            let bound = |v: Value| typed_value_in(&kinds, &author, &v).map_err(|e| e.or(client));
            let fault = bound(json!("0190c0de-0000-7000-8000-000000000001")).err();
            assert_eq!(fault.as_ref().map(ApiError::status), Some(500));
            // The kind's name stays in the server log; the caller reads only that the server failed.
            let message = fault.map(|e| e.public_message()).unwrap_or_default();
            assert_eq!(message, "Internal server error.");
            // A value that is no key of the link's kind is still the caller's bad value.
            assert_eq!(bound(json!(7)).err().map(|e| e.status()), Some(400));
        }
    }
}
