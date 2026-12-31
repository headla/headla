//! The link of a field that points at the users (issue #393, `headla-core` `users/link.rs`): a row in `headla_relations` that
//! names `users`, from which the data model reads the link back, and the trigger of the collection's table that refuses an id that
//! is no person (the ids of the users are text, so no foreign key can keep a uuid). Deleting a person empties the fields that held
//! them. Both functions look the fields up in `headla_relations` each time, so renaming a collection or a field keeps them right.
//! They are made with the first such field (`CREATE OR REPLACE`), not by a migration: the migration of the last release is fixed.

use crate::{db_err, ddl, Tx};
use headla_core::users::link::{points_at_users, USERS};
use headla_core::{ApiResult, Field};

/// Refuses an id that is no person, with the code and the detail of a foreign key (so the answer names the field and the value).
const CHECK: &str = r#"CREATE OR REPLACE FUNCTION headla_user_links_check() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE
    link record;
    held text;
BEGIN
    FOR link IN SELECT from_field FROM headla_relations WHERE from_collection = TG_TABLE_NAME AND to_collection = 'users' LOOP
        held := to_jsonb(NEW) ->> link.from_field;
        IF held IS NOT NULL AND NOT EXISTS (SELECT 1 FROM headla_users u WHERE u.id = held) THEN
            RAISE EXCEPTION USING ERRCODE = 'foreign_key_violation',
                MESSAGE = format('insert or update on table "%s" violates the link of "%s" to the users', TG_TABLE_NAME, link.from_field),
                DETAIL = format('Key (%s)=(%s) is not present in table "headla_users".', link.from_field, held);
        END IF;
    END LOOP;
    RETURN NEW;
END $$"#;

/// Empties every field that held a person who is deleted.
const CLEAR: &str = r#"CREATE OR REPLACE FUNCTION headla_user_links_clear() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path FROM CURRENT AS $$
DECLARE
    link record;
BEGIN
    FOR link IN SELECT from_collection, from_field FROM headla_relations WHERE to_collection = 'users' LOOP
        EXECUTE format('UPDATE %I SET %I = NULL WHERE %I::text = $1', link.from_collection, link.from_field, link.from_field)
            USING OLD.id;
    END LOOP;
    RETURN OLD;
END $$"#;

const ON_DELETE: &str =
    "CREATE OR REPLACE TRIGGER headla_users_clear_links AFTER DELETE ON headla_users \
    FOR EACH ROW EXECUTE FUNCTION headla_user_links_clear()";

/// The trigger that checks every field of `table` that points at the users (one per table; making it again replaces it).
pub(crate) fn trigger_sql(table: &str) -> String {
    format!(
        "CREATE OR REPLACE TRIGGER {} BEFORE INSERT OR UPDATE ON {} FOR EACH ROW EXECUTE FUNCTION headla_user_links_check()",
        ddl::ident("headla_user_links"),
        ddl::ident(table)
    )
}

/// Record the link of field `f` of `coll` and check it from now on (nothing for a field that does not point at the users).
pub(crate) async fn record(tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()> {
    if !points_at_users(f) {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO headla_relations (from_collection, from_field, to_collection, on_delete) VALUES ($1, $2, $3, 'SET NULL')",
    )
    .bind(coll)
    .bind(&f.field)
    .bind(USERS)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    for statement in [
        CHECK.to_string(),
        CLEAR.to_string(),
        ON_DELETE.to_string(),
        trigger_sql(coll),
    ] {
        ddl::run(tx, statement).await.map_err(|e| db_err(e, true))?;
    }
    Ok(())
}
