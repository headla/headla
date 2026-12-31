//! What the activity log keeps of an item change: the row before and after,
//! cut down to the fields that changed. The logged writes fill the activity entry of one insert, update or delete, for a
//! single write and for each write of a batch alike (issue #531).

use super::select::StoredRows;
use super::{fetch_on, write};
use crate::tx::Tx;
use crate::{db_err, ddl};
use headla_core::*;
use sea_query::LockType;
use serde_json::{Map, Value};

/// From here on `tx` runs as the connection user, not the caller's database role.
async fn as_connection_user(tx: &mut Tx) -> ApiResult<()> {
    let reset = sqlx::query("RESET ROLE").execute(&mut **tx).await;
    reset.map(|_| ()).map_err(|e| db_err(e, true))
}

/// From here on `tx` runs as the caller again.
async fn as_caller(tx: &mut Tx, caller: &Caller) -> ApiResult<()> {
    if caller.superuser {
        return Ok(());
    }
    ddl::run(tx, ddl::set_local_role(caller.db_role()))
        .await
        .map_err(|e| db_err(e, true))
}

/// The fields whose value differs between two rows: (before, after). A field
/// that exists on one side only counts as changed.
pub fn changed(before: &Value, after: &Value) -> (Value, Value) {
    let (mut old, mut new) = (Map::new(), Map::new());
    let empty = Map::new();
    let (b, a) = (
        before.as_object().unwrap_or(&empty),
        after.as_object().unwrap_or(&empty),
    );
    for key in b.keys().chain(a.keys().filter(|k| !b.contains_key(*k))) {
        let (x, y) = (b.get(key), a.get(key));
        if x != y {
            old.insert(key.clone(), x.cloned().unwrap_or(Value::Null));
            new.insert(key.clone(), y.cloned().unwrap_or(Value::Null));
        }
    }
    (Value::Object(old), Value::Object(new))
}

/// The logged writes of one transaction, as `caller`. Every row they read has the exact columns as text, so a version, an activity entry and
/// what is worked out from the stored item hold each digit of a decimal (issue #1855).
pub struct Logged<'a> {
    caller: &'a Caller,
    rows: StoredRows,
}

impl<'a> Logged<'a> {
    pub fn by(caller: &'a Caller) -> Logged<'a> {
        Logged {
            caller,
            rows: StoredRows::default(),
        }
    }

    /// The row as JSON (None when it does not exist). Read as the connection user,
    /// not the caller's database role: a role that may write but not read (insert
    /// only, say) must not fail here. Who may read the values is decided when the
    /// log is read. The caller's role is switched back afterwards.
    async fn snapshot(&mut self, tx: &mut Tx, coll: &str, id: Key) -> ApiResult<Option<Value>> {
        as_connection_user(tx).await?;
        let sel = self.rows.of(tx, coll).await?.by_id(id)?;
        let rows = fetch_on(tx, sel).await?;
        as_caller(tx, self.caller).await?;
        Ok(rows.into_iter().next().map(Value::Object))
    }

    /// The item as the caller sees it (None when it is not there for them), read `FOR NO KEY UPDATE`, so a write at the same time waits and
    /// then reads what this transaction wrote, while a save about the item (`write::keep_there`) and this one do not wait for each other.
    pub async fn locked(&mut self, tx: &mut Tx, coll: &str, id: Key) -> ApiResult<Option<Item>> {
        // The caller may not read the data model, so it is looked up as the connection user.
        if !self.rows.0.contains_key(coll) {
            as_connection_user(tx).await?;
            self.rows.of(tx, coll).await?;
            as_caller(tx, self.caller).await?;
        }
        let mut sel = self.rows.of(tx, coll).await?.by_id(id)?;
        sel.lock(LockType::NoKeyUpdate);
        Ok(fetch_on(tx, sel).await?.into_iter().next())
    }

    /// Insert `row` into `coll` (with key `id` when given) and fill `audit` with the item, its key and the row it became.
    pub async fn insert(
        &mut self,
        tx: &mut Tx,
        (coll, row): (&str, &Row),
        id: Option<Key>,
        audit: &mut Audit,
    ) -> ApiResult<Key> {
        let id = write::insert(tx, coll, row, id).await?;
        audit.item.get_or_insert_with(|| id.to_string());
        audit.after = self.snapshot(tx, coll, id).await?;
        audit.snapshot = audit.after.clone();
        Ok(id)
    }

    /// Update item `id` of `coll` with `row` and fill `audit` with the fields that changed; false when the caller sees no such
    /// item (and `audit` is left as it was).
    pub async fn update(
        &mut self,
        tx: &mut Tx,
        (coll, row): (&str, &Row),
        id: Key,
        audit: &mut Audit,
    ) -> ApiResult<bool> {
        let before = self.snapshot(tx, coll, id).await?;
        if !write::update(tx, coll, id, row).await? {
            return Ok(false);
        }
        let after = self.snapshot(tx, coll, id).await?;
        if let (Some(b), Some(a)) = (before, after) {
            let (old, new) = changed(&b, &a);
            audit.before = Some(old);
            audit.after = Some(new);
            audit.snapshot = Some(a);
        }
        Ok(true)
    }

    /// Delete item `id` of `coll` and keep the row it was in `audit`; false when the caller sees no such item.
    pub async fn delete(
        &mut self,
        tx: &mut Tx,
        coll: &str,
        id: Key,
        audit: &mut Audit,
    ) -> ApiResult<bool> {
        audit.before = self.snapshot(tx, coll, id).await?;
        write::delete(tx, coll, id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_changed_fields_are_kept() {
        let before = json!({"id": 1, "title": "Old", "views": 3, "date_updated": "a"});
        let after = json!({"id": 1, "title": "New", "views": 3, "date_updated": "b"});
        let (old, new) = changed(&before, &after);
        assert_eq!(old, json!({"title": "Old", "date_updated": "a"}));
        assert_eq!(new, json!({"title": "New", "date_updated": "b"}));
    }

    #[test]
    fn nothing_changed_gives_empty_objects_and_missing_sides_are_null() {
        let row = json!({"a": 1});
        assert_eq!(changed(&row, &row), (json!({}), json!({})));
        let (old, new) = changed(&json!({"a": 1}), &json!({"a": 1, "b": 2}));
        assert_eq!((old, new), (json!({"b": null}), json!({"b": 2})));
        assert_eq!(changed(&Value::Null, &Value::Null), (json!({}), json!({})));
    }
}
