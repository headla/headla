//! Making a collection: what a new one looks like, for a request of a person and for the system collections Headla makes itself.

use super::*;
use headla_core::model::check_system_collection;

impl SchemaService {
    /// Make the system collection `new`, whose name no request may use (issue #1378).
    pub(crate) async fn create_system_collection(
        &self,
        new: NewCollection,
        acc: &Caller,
    ) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        check_system_collection(&a, &new.name)?;
        self.make(described(&a, new)?, acc).await
    }

    /// Make the collection `c`, which was checked.
    pub(super) async fn make(&self, c: Collection, acc: &Caller) -> ApiResult<()> {
        let audit = Audit::new(acc, "create", "collections", &c.collection);
        self.save(|schema| async move { schema.create_collection(&c, audit).await })
            .await
    }
}

/// The collection a request asks for, after its name, fields, icon and colour are checked against the data model.
pub(super) fn checked_collection(snap: &Snapshot, new: NewCollection) -> ApiResult<Collection> {
    check_collection_name(snap, &new.name)?;
    described(snap, new)
}

/// The collection `new` describes, after everything but its name is checked.
fn described(snap: &Snapshot, new: NewCollection) -> ApiResult<Collection> {
    let id_type =
        headla_core::model::id_types::chosen(&new.id_type, headla_core::model::id_types::DEFAULT)?;
    headla_core::model::id_types::check_single(&new.name, new.is_single, &id_type)?;
    let mut fields = vec![Field::primary_key_for(&id_type)];
    for f in new.fields.into_iter().filter(|f| f.field != "id") {
        check_new_field(snap, &new.name, &fields, &f)?;
        fields.push(check_field(&f)?);
    }
    check_icon(&new.icon)?;
    check_color(&new.color)?;
    set_link_keys(&mut fields, &|n| {
        snap.collection(n).map(|c| c.id_spec().key_kind())
    });
    let made = Collection {
        id_type,
        collection: new.name,
        icon: if new.icon.is_empty() {
            "folder".into()
        } else {
            new.icon
        },
        color: new.color,
        description: new.description,
        is_single: new.is_single,
        title_field: None,
        group: None,
        sort: 0,
        singular: None,
        plural: None,
        label: None,
        // The language its long texts are searched in, saved with it (issue #293); empty: `simple`.
        search_language: headla_core::search::language::checked(&new.search_language)?,
        fields,
        indexes: vec![],
    };
    // The formulas and rules are checked with the fields they read, like those of a field made by hand.
    headla_core::items::rules::check_collection(&made)?;
    Ok(made)
}
