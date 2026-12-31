//! Column definitions (sea-query) and the `headla_fields` / `headla_relations` rows.

use crate::repositories::shared::rows::RunIn;
use crate::Tx;
use headla_core::*;
use sea_query::{Alias, ColumnDef, ForeignKeyCreateStatement};
use serde_json::json;
use sqlx::postgres::PgArguments;
use sqlx::query::Query;
use sqlx::Postgres;

/// `id bigserial PRIMARY KEY` for a number collection, `id uuid PRIMARY KEY` for a UUID collection (Headla makes the UUID), `id text
/// PRIMARY KEY` for a text collection (the person gives the key, issue #509).
pub(crate) fn primary_key(kind: headla_core::model::id_types::KeyKind) -> ColumnDef {
    let ty = crate::query::key_kinds::of(kind).primary_type();
    ColumnDef::new(Alias::new("id"))
        .custom(Alias::new(ty))
        .primary_key()
        .to_owned()
}

/// Column definition for CREATE TABLE / ADD COLUMN (without the relation). A link to a collection of UUID or text keys has the type of
/// those keys, so it holds the keys of that collection (issues #286, #509); every other field has the column of its type.
pub(crate) fn column(f: &Field) -> ColumnDef {
    let mut c = match crate::query::link_column_type(f) {
        Some(ty) => ColumnDef::new(sea_query::Alias::new(f.field.as_str()))
            .custom(sea_query::Alias::new(ty))
            .to_owned(),
        None => crate::query::types::column_of(f),
    };
    if super::relations::of(f).is_some_and(|k| k.not_null(f)) {
        c.not_null();
    }
    if f.unique {
        // PostgreSQL names it; `unique_constraints` finds it again.
        c.unique_key();
    }
    c
}

/// The constraint that keeps the relation of a field (asked from its relation kind).
pub(crate) fn relation(table: &str, f: &Field) -> Option<ForeignKeyCreateStatement> {
    super::relations::of(f)?.create_fk(table, f)
}

/// The unique constraints on `field` of `table` alone, found by what they belong to: their names say nothing for sure, because PostgreSQL
/// cuts a long one and gives a taken one a number, and a rename of the table or the column leaves them (issue #1857). `::name` cuts a key of
/// 64 characters, from before that issue, as PostgreSQL cut the name of its column (issue #1925).
pub(crate) async fn unique_constraints(
    tx: &mut Tx,
    table: &str,
    field: &str,
) -> ApiResult<Vec<String>> {
    sqlx::query_scalar(
        "SELECT c.conname::text FROM pg_constraint c
         JOIN pg_attribute a ON a.attrelid = c.conrelid AND c.conkey = ARRAY[a.attnum]
         WHERE c.conrelid = $1::regclass AND c.contype = 'u' AND a.attname = $2::name",
    )
    .bind(crate::ddl::ident(table))
    .bind(field)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| crate::db_err(e, true))
}

/// Options as stored: `{}` for none.
pub(crate) fn options(v: &serde_json::Value) -> serde_json::Value {
    if v.is_null() {
        json!({})
    } else {
        v.clone()
    }
}

/// The indexes a search of the field uses: the trigram index of a text (made only when the extension is there; `headla_trgm_index` in
/// migrations/0001_initial.sql) and the GIN index on the words of a long text whose `full_text` switch is on (issues #29, #293;
/// [`super::full_text`]).
async fn search_indexes(tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()> {
    let ty = crate::query::types::of(f.field_type);
    if ty.trigram() {
        sqlx::query("SELECT headla_trgm_index($1, $2)")
            .bind(coll)
            .bind(&f.field)
            .run_in(tx)
            .await?;
    }
    if ty.full_text() && f.full_text {
        super::full_text::index(tx, coll, &f.field)
            .await
            .map_err(|e| crate::db_err(e, true))?;
    }
    Ok(())
}

/// The field's presentation, bound last in the order both the insert and the update of `headla_fields` list it: control,
/// control options, format, format options, label, whether it is searched, its place in the item form, its layout there
/// (width, section heading, fold; issue #284), its formula and its rules (issue #95).
pub(crate) fn presentation<'q>(
    q: Query<'q, Postgres, PgArguments>,
    f: &'q Field,
) -> Query<'q, Postgres, PgArguments> {
    q.bind(f.control.as_deref())
        .bind(options(&f.control_options))
        .bind(f.format.as_deref())
        .bind(options(&f.format_options))
        .bind(&f.label)
        .bind(f.searchable)
        .bind(f.place.map(|p| p.api_name()))
        .bind(f.width.map(|w| w.api_name()))
        .bind(f.section.as_deref())
        .bind(f.collapsible)
        .bind(f.formula.as_deref())
        .bind(json!(f.rules))
}

/// Describe a field (and its relation) in the system tables.
pub(crate) async fn insert_field_row(
    tx: &mut Tx,
    coll: &str,
    f: &Field,
    sort: i32,
) -> ApiResult<()> {
    let kind = serde_json::to_value(f.field_type)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or("string".into());
    let q = sqlx::query(
        "INSERT INTO headla_fields
           (collection, field, type, required, readonly, hidden, is_unique, default_value, choices, kind, help_text, sort,
            control, control_options, format, format_options, label, searchable, place, width, section, collapsible, formula, rules,
            full_text)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25)",
    )
    .bind(coll)
    .bind(&f.field)
    .bind(kind)
    .bind(f.required)
    .bind(f.readonly)
    .bind(f.hidden)
    .bind(f.unique)
    .bind(if f.default_value.is_null() { None } else { Some(f.default_value.clone()) })
    .bind(json!(f.choices))
    .bind(f.kind.clone())
    .bind(&f.help_text)
    .bind(sort);
    presentation(q, f).bind(f.full_text).run_in(tx).await?;
    search_indexes(tx, coll, f).await?;
    match super::relations::of(f) {
        Some(kind) => kind.record(tx, coll, f).await?,
        None => crate::repositories::users::link::record(tx, coll, f).await?,
    }
    if f.index && f.has_column() {
        let fields = [f.field.clone()];
        let name = headla_core::model::index::index_name(coll, &fields);
        super::indexes::record(tx, coll, &name, &fields, false).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_query::{PostgresQueryBuilder, Table};

    #[test]
    fn create_table_ddl() {
        let mut slug = Field::new("slug", FieldType::String);
        slug.unique = true;
        let mut author = Field::new("author", FieldType::M2o);
        author.related_collection = Some("authors".into());
        // A uuid that points at the users is a plain uuid column (the ids of the users are text): a trigger keeps it (issue #393 review).
        let mut owner = Field::new("owner", FieldType::Uuid);
        owner.related_collection = Some("users".into());
        // A link to a collection of UUID keys is a `uuid` column (issue #976); a field that is no link keeps its type even when it
        // names a kind of key.
        let mut editor = Field::new("editor", FieldType::M2o);
        editor.related_collection = Some("people".into());
        editor.related_key = Some(headla_core::model::key_kinds::uuid::kind());
        let mut code = Field::new("code", FieldType::String);
        code.related_key = Some(headla_core::model::key_kinds::uuid::kind());
        let mut create = Table::create();
        create
            .table(Alias::new("articles"))
            .col(primary_key(headla_core::model::id_types::KeyKind::default()));
        for f in [&slug, &author, &owner, &editor, &code] {
            create.col(column(f));
            if let Some(mut fk) = relation("articles", f) {
                create.foreign_key(&mut fk);
            }
        }
        let sql = create.to_string(PostgresQueryBuilder);
        assert!(
            sql.starts_with("CREATE TABLE \"articles\" ( \"id\" bigserial PRIMARY KEY"),
            "{sql}"
        );
        assert!(sql.contains("\"slug\" text UNIQUE"), "{sql}");
        assert!(sql.contains("\"author\" bigint"), "{sql}");
        assert!(sql.contains("\"editor\" uuid"), "{sql}");
        assert!(sql.contains("\"code\" text"), "{sql}");
        assert!(
            sql.contains(
                "FOREIGN KEY (\"author\") REFERENCES \"authors\" (\"id\") ON DELETE SET NULL"
            ),
            "{sql}"
        );
        assert!(
            sql.contains("\"owner\" uuid") && !sql.contains("headla_users"),
            "{sql}"
        );
        assert_eq!(
            crate::repositories::users::link::trigger_sql("articles"),
            "CREATE OR REPLACE TRIGGER \"headla_user_links\" BEFORE INSERT OR UPDATE ON \"articles\" FOR EACH ROW EXECUTE FUNCTION headla_user_links_check()"
        );
    }
}
