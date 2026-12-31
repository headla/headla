//! SchemaService: collections and fields. Each change runs real DDL through
//! the schema repository; reads come from the cached snapshot.

mod fields;
mod import;
mod indexes;
mod layout;
mod look;
mod make;
mod order;
mod patch;
mod patch_rules;
mod relations;
mod rename;
mod repair;

pub use import::{ImportPreview, Imported};
pub use layout::apply as apply_layout;
pub use order::Place;
pub use patch::{
    apply_collection, apply_field, check_color, check_group, check_icon, check_label, check_name,
    check_sort, CollectionPatch, FieldPatch,
};
pub use rename::{OldKeys, OldKeysRead, Request as RenameRequest};

use make::checked_collection;

use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use crate::shared::saved::save_with_policies;
use headla_access::{model_view, written_view, SeenCollection};
use headla_core::*;
use headla_db::{ItemRepository, Repositories, SchemaRepository};
use std::future::Future;
use std::sync::Arc;

pub struct SchemaService {
    ctx: Arc<Context>,
    schema: Arc<dyn SchemaRepository>,
    items: Arc<dyn ItemRepository>,
}

crate::opaque_debug!(SchemaService);

impl CrudService for SchemaService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// A new collection.
#[derive(Debug)]
pub struct NewCollection {
    pub name: String,
    pub is_single: bool,
    /// Lucide icon name; empty = "folder".
    pub icon: String,
    /// `#rrggbb`; empty = the default colour.
    pub color: String,
    pub description: String,
    /// The ID type of the items: `number`, `uuid4` or `uuid7` (see `model::id_types`).
    pub id_type: String,
    /// The search language of its long texts, a text search configuration such as `english`; empty: `simple` (issue #293).
    pub search_language: String,
    pub fields: Vec<Field>,
}

impl NewCollection {
    /// A collection `name` with number keys, no icon, colour or description, and `fields`.
    pub fn numbered(name: &str, fields: Vec<Field>) -> NewCollection {
        NewCollection {
            id_type: "number".into(),
            name: name.into(),
            is_single: false,
            icon: String::new(),
            color: String::new(),
            description: String::new(),
            search_language: String::new(),
            fields,
        }
    }
}

/// The schema service, wired to its repositories.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> SchemaService {
    SchemaService::new(ctx.clone(), repos.schema.clone(), repos.items.clone())
}

impl SchemaService {
    pub fn new(
        ctx: Arc<Context>,
        schema: Arc<dyn SchemaRepository>,
        items: Arc<dyn ItemRepository>,
    ) -> SchemaService {
        SchemaService { ctx, schema, items }
    }

    /// The model as the caller may see it (`headla_access::model_view`): every model answer is made from this.
    pub async fn model_view(&self, acc: &Caller) -> ApiResult<Vec<SeenCollection>> {
        Ok(model_view(&*self.access().await?, acc))
    }

    /// One collection as the caller may see it, else 403 (the same answer as for a collection that does not exist).
    pub async fn model_view_of(&self, name: &str, acc: &Caller) -> ApiResult<SeenCollection> {
        self.model_view(acc)
            .await?
            .into_iter()
            .find(|c| c.collection == name)
            .ok_or_else(ApiError::forbidden)
    }

    /// The collection the caller just changed with `privilege` (`insert` or `update`) on `headla:schema`, as it may see it, with the
    /// fields an `insert` `named` (`headla_access::written_view`): a change that went through is answered, also to a caller who may
    /// not read the model, and shows no other field the caller may not see (issue #743).
    pub async fn model_view_written(
        &self,
        name: &str,
        privilege: &str,
        named: &[&str],
        acc: &Caller,
    ) -> ApiResult<SeenCollection> {
        written_view(&*self.access().await?, acc, name, privilege, named)
            .ok_or_else(ApiError::forbidden)
    }

    /// A collection after a change, without a permission check.
    pub async fn find(&self, name: &str) -> ApiResult<Collection> {
        self.access()
            .await?
            .collection(name)
            .cloned()
            .ok_or_else(ApiError::forbidden)
    }

    /// Every collection, for the export of the model (needs `headla:schema` select).
    pub async fn model_view_all(&self, acc: &Caller) -> ApiResult<Vec<SeenCollection>> {
        let a = self.require(acc, "headla:schema", "select").await?;
        Ok(model_view(&a, acc))
    }

    pub async fn create_collection(&self, new: NewCollection, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        self.make(checked_collection(&a, new)?, acc).await
    }

    pub async fn update_collection(
        &self,
        name: &str,
        p: &CollectionPatch,
        acc: &Caller,
    ) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "update").await?;
        let c = a.collection(name).ok_or_else(ApiError::forbidden)?;
        let changed = apply_collection(c, p)?;
        self.schema
            .update_collection(&changed, Audit::new(acc, "update", "collections", name))
            .await?;
        self.written().await;
        Ok(())
    }

    pub async fn delete_collection(&self, name: &str, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "delete").await?;
        if a.collection(name).is_none() {
            return Err(ApiError::forbidden());
        }
        headla_core::model::system::check_collection_may_go(name, "deleted")?;
        let audit = Audit::new(acc, "delete", "collections", name);
        let name = name.to_string();
        self.save(|schema| async move { schema.delete_collection(&name, audit).await })
            .await
    }

    /// Save a change of the data model with `save`, which gets the schema, and make the database policies again.
    async fn save<F>(&self, save: impl FnOnce(Arc<dyn SchemaRepository>) -> F) -> ApiResult<()>
    where
        F: Future<Output = ApiResult<()>> + Send + 'static,
    {
        save_with_policies(&self.ctx, &self.schema, save(self.schema.clone()))
            .await?
            .with_policies()
    }
}

#[cfg(test)]
#[path = "relations_tests.rs"]
mod relations_tests;

#[cfg(test)]
#[path = "stays_tests.rs"]
mod stays_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{actions, services};
    use serde_json::json;

    fn snap() -> Snapshot {
        Snapshot {
            collections: vec![Collection {
                collection: "articles".into(),
                fields: vec![Field::primary_key()],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn new(name: &str) -> NewCollection {
        NewCollection::numbered(name, vec![])
    }

    #[tokio::test]
    async fn collections_are_named_and_secured() {
        let (s, f) = services(snap());
        let sys = Caller::system(None);
        assert!(s
            .schema
            .create_collection(new("users"), &sys)
            .await
            .is_err());
        assert!(s
            .schema
            .create_collection(new("Pages"), &sys)
            .await
            .is_err());
        assert!(s
            .schema
            .create_collection(new("pages"), &Caller::anon())
            .await
            .is_err());
        assert!(s.schema.create_collection(new("pages"), &sys).await.is_ok());
        assert_eq!(actions(&f.log), vec!["create collections pages"]);
        assert_eq!(f.schema.syncs.lock().map(|n| *n).ok(), Some(1));
        // `files` is Headla's own (issue #1378): no caller makes it, only Headla does, and only a name of its list goes in that way.
        assert!(s
            .schema
            .create_collection(new("files"), &sys)
            .await
            .is_err());
        let preview = s.schema.preview_collection(new("files"), &sys).await;
        assert!(preview.is_err());
        let own = |name| s.schema.create_system_collection(new(name), &sys);
        assert!(own("tags").await.is_err());
        assert!(own("files").await.is_ok());
        assert_eq!(actions(&f.log).last().unwrap(), "create collections files");
        assert_eq!(f.schema.syncs.lock().map(|n| *n).ok(), Some(2));
    }

    #[tokio::test]
    async fn fields_follow_the_rules() {
        let (s, f) = services(snap());
        let sys = Caller::system(None);
        let _ = f
            .items
            .rows
            .lock()
            .map(|mut r| r.push(("articles".into(), Key::Number(1), Default::default())));
        let mut title = Field::new("title", FieldType::String);
        title.required = true;
        let needs_default = s.schema.create_field("articles", title.clone(), &sys).await;
        assert!(matches!(needs_default, Err(ApiError::InvalidPayload(_))));
        title.default_value = json!("Untitled");
        assert!(s.schema.create_field("articles", title, &sys).await.is_ok());
        assert!(s.schema.delete_field("articles", "id", &sys).await.is_err());
        let bad_default = FieldPatch {
            default_value: Some(json!("x")),
            ..Default::default()
        };
        let mut snap = snap();
        snap.collections[0]
            .fields
            .push(Field::new("views", FieldType::Integer));
        let (s2, _) = services(snap);
        assert!(s2
            .schema
            .update_field("articles", "views", &bad_default, &sys)
            .await
            .is_err());
    }
}
