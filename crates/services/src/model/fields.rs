//! SchemaService fields: add (filling existing rows), change options, remove. The first short text a collection gets becomes the field that
//! names its items (issue #259), so moving fields about never changes what the items are called.

use super::patch::{apply_field, FieldPatch};
use super::SchemaService;
use crate::files::definition;
use crate::shared::crud::CrudService;
use headla_core::model::own_options;
use headla_core::model::system::check_field_may_go;
use headla_core::*;

impl SchemaService {
    /// A new field of `coll` as it will be stored, after the checks, and the position it takes.
    pub(super) async fn checked_new_field(
        &self,
        a: &headla_access::Access,
        coll: &str,
        f: Field,
    ) -> ApiResult<(Field, i32)> {
        let c = a.collection(coll).ok_or_else(ApiError::forbidden)?;
        check_new_field(a, coll, &c.fields, &f)?;
        let mut f = check_field(&f)?;
        // Help Headla writes, sent back translated for a field that is made again, is saved as its English source (issue #1313).
        f.help_text = i18n::builtin::saved_help(c, &f, &f.help_text);
        let mut with = c.clone();
        with.fields.push(f.clone());
        headla_core::items::rules::check_change(&with, &[&f.field])?;
        set_link_keys(std::slice::from_mut(&mut f), &|n| {
            a.collection(n).map(|c| c.id_spec().key_kind())
        });
        if f.required
            && f.default_value.is_null()
            && f.kind.is_none()
            && self.items.has_items(coll).await?
        {
            return Err(ApiError::invalid_payload(
                "A required field needs a default value while the collection already has items.",
            ));
        }
        Ok((f, c.fields.len() as i32))
    }

    pub async fn create_field(&self, coll: &str, f: Field, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        let (f, sort) = self.checked_new_field(&a, coll, f).await?;
        let titled = a.collection(coll).and_then(|c| first_title(c, &f));
        let audit = Audit::new(acc, "create", "fields", format!("{coll}.{}", f.field));
        let fill = fill_value(&f);
        self.schema
            .add_field(coll, &f, fill.as_ref(), sort, audit)
            .await?;
        if let Some(c) = titled {
            let audit = Audit::new(acc, "update", "collections", coll);
            self.schema.update_collection(&c, audit).await?;
        }
        self.written().await;
        Ok(())
    }

    /// Change a field's options (type and name stay the same).
    pub async fn update_field(
        &self,
        coll: &str,
        field: &str,
        p: &FieldPatch,
        acc: &Caller,
    ) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "update").await?;
        let c = a.collection(coll).ok_or_else(ApiError::forbidden)?;
        let old = c.field(field).ok_or_else(ApiError::forbidden)?;
        let f = apply_field(c, old, p)?;
        own_options::check(coll, old, &f, definition::made(field).as_ref())?;
        check_default(coll, &f)?;
        let mut with = c.clone();
        with.fields
            .iter_mut()
            .filter(|x| x.field == field)
            .for_each(|x| *x = f.clone());
        headla_core::items::rules::check_change(&with, &[field])?;
        let audit = Audit::new(acc, "update", "fields", format!("{coll}.{field}"));
        self.schema.update_field(coll, old, &f, audit).await?;
        self.written().await;
        Ok(())
    }

    pub async fn delete_field(&self, coll: &str, field: &str, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "delete").await?;
        if field == "id" {
            return Err(ApiError::invalid_payload(
                "The primary key can't be deleted.",
            ));
        }
        let c = a.collection(coll).ok_or_else(ApiError::forbidden)?;
        if c.field(field).is_none() {
            return Err(ApiError::forbidden());
        }
        check_field_may_go(coll, field, "deleted")?;
        let mut without = c.clone();
        without.fields.retain(|x| x.field != field);
        headla_core::items::rules::check_change(&without, &[])?;
        let audit = Audit::new(acc, "delete", "fields", format!("{coll}.{field}"));
        let (coll, field) = (coll.to_string(), field.to_string());
        self.save(|schema| async move { schema.delete_field(&coll, &field, audit).await })
            .await
    }
}

/// What a new column holds in existing rows.
pub(super) fn fill_value(f: &Field) -> Option<ColumnValue> {
    match f.kind.as_deref() {
        Some("date-created") | Some("date-updated") => Some(ColumnValue::Now),
        Some("uuid") => Some(ColumnValue::NewUuid),
        _ if f.default_value.is_null() => None,
        _ => Some(ColumnValue::Value(f.default_value.clone().into())),
    }
}

/// The collection as it is once it has `field` when that is the first short text it gets and nothing names its items yet: `field` names them,
/// from then on, whatever the order of the fields.
fn first_title(c: &Collection, field: &Field) -> Option<Collection> {
    let short_text =
        |f: &Field| f.field_type.api_name() == "string" && f.kind.is_none() && !f.hidden;
    let plain = short_text(field);
    let has_text = c.fields.iter().any(short_text);
    (c.title_field.is_none() && plain && !has_text).then(|| Collection {
        title_field: Some(field.field.clone()),
        ..c.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(name: &str) -> Field {
        Field::new(name, FieldType::String)
    }

    fn collection(fields: Vec<Field>, title: Option<&str>) -> Collection {
        Collection {
            collection: "products".into(),
            fields,
            title_field: title.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn the_first_short_text_names_the_items_and_no_later_field_takes_it_over() {
        let empty = collection(vec![Field::primary_key()], None);
        let named = first_title(&empty, &text("name")).and_then(|c| c.title_field);
        assert_eq!(named.as_deref(), Some("name"));
        // A second short text, or a collection that has a title field, changes nothing.
        let with_name = collection(vec![Field::primary_key(), text("name")], None);
        assert!(first_title(&with_name, &text("status")).is_none());
        let set = collection(vec![Field::primary_key()], Some("sku"));
        assert!(first_title(&set, &text("name")).is_none());
        // A number, or a hidden text, is not a name.
        assert!(first_title(&empty, &Field::new("views", FieldType::Integer)).is_none());
        let mut hidden = text("secret");
        hidden.set_hidden(true);
        assert!(first_title(&empty, &hidden).is_none());
    }

    #[test]
    fn a_new_column_is_filled_by_its_kind_and_by_its_default() {
        let kind = |kind: &str| {
            let mut f = text("x");
            f.kind = Some(kind.into());
            fill_value(&f)
        };
        assert!(matches!(kind("uuid"), Some(ColumnValue::NewUuid)));
        assert!(matches!(kind("date-created"), Some(ColumnValue::Now)));
        assert!(fill_value(&text("plain")).is_none());
    }
}
