//! The `o2o` recipe: a one-to-one. The collection `collection` gets a field that holds the id of one item of `related`, kept
//! with a foreign key and a `UNIQUE` constraint (and `NOT NULL` when the field is required), with the chosen `ON DELETE`
//! rule. When the request names an alias, `related` also gets a field with no column that shows the one item pointing at it.

use crate::items::told;
use super::{existing, named, Plan, Recipe, RelationRequest, Step};
use crate::error::{ApiError, ApiResult};
use crate::model::relations::{self, DeleteRule};
use crate::model::{check_new_field, Field, Snapshot};
use crate::presentation::Meta;

crate::registry_entry! {
    /// The one-to-one recipe.
    OneToOne: "o2o", order 40
}

/// The key field: unique, required when asked, with the rule asked for (the default when none).
fn key_field(req: &RelationRequest, name: &str) -> ApiResult<Field> {
    let kind = relations::kind("o2o")
        .ok_or_else(|| ApiError::internal("the one-to-one relation kind is not registered"))?;
    let mut f = kind.define(name, &req.related);
    f.required = req.required;
    if let Some(text) = req.on_delete.as_deref().filter(|t| !t.trim().is_empty()) {
        let rule = DeleteRule::parse(text)
            .filter(|r| kind.delete_rules().contains(r))
            .ok_or_else(|| ApiError::field("on_delete", format!("\"{text}\" is not a rule for a one-to-one.", text = told(text))))?;
        f.on_delete = Some(rule);
    }
    if req.required && f.on_delete.unwrap_or(kind.delete_rule()) == DeleteRule::SetNull {
        return Err(ApiError::field(
            "on_delete",
            "A required one-to-one cannot be set to empty when its target is deleted: choose \"delete the item too\" or \"refuse to delete\".",
        ));
    }
    Ok(f)
}

/// The field of `related` that shows the item that points at it, when the request names one.
fn inverse(snap: &Snapshot, req: &RelationRequest, key: &Field) -> ApiResult<Option<Step>> {
    let Some(name) = req.alias.as_deref().map(str::trim).filter(|n| !n.is_empty()) else {
        return Ok(None);
    };
    let other = existing(snap, &req.related)?;
    let mut f = relations::kind("o2o-inverse")
        .map(|k| k.define(name, &req.collection))
        .ok_or_else(|| ApiError::internal("the one-to-one relation kind is not registered"))?;
    f.related_field = Some(key.field.clone());
    let mut fields = other.fields.clone();
    if req.related == req.collection {
        fields.push(key.clone());
    }
    check_new_field(snap, &req.related, &fields, &f)?;
    Ok(Some(Step::AddField {
        collection: req.related.clone(),
        sort: fields.len() as i32,
        field: Box::new(f),
    }))
}

/// The plan that turns the many-to-one field `field` of `collection` into a one-to-one (its column gets a `UNIQUE`
/// constraint), with the field that shows the item on the other side when `alias` names one. Whether any target is linked
/// twice is a question for the data (`SchemaService::convert_to_one_to_one`), not for the schema.
pub fn convert(
    snap: &Snapshot,
    (collection, field): (&str, &str),
    alias: Option<&str>,
) -> ApiResult<Plan> {
    let owner = existing(snap, collection)?;
    let f = owner
        .field(field)
        .filter(|f| relations::of(f).is_some_and(|k| k.id() == "m2o"))
        .ok_or_else(|| ApiError::invalid_payload(format!("\"{collection}.{field}\" is not a many-to-one field.", collection = told(collection), field = told(field))))?;
    let related = f.related_collection.clone().unwrap_or_default();
    let req = RelationRequest {
        junction_id_type: None,
        collection: collection.to_string(),
        related,
        alias: alias.map(String::from),
        ..Default::default()
    };
    let mut steps = vec![Step::OneToOne {
        collection: collection.to_string(),
        field: field.to_string(),
    }];
    steps.extend(inverse(snap, &req, f)?);
    Ok(Plan { steps })
}

impl Recipe for OneToOne {
    fn meta(&self) -> Meta {
        Meta {
            label: "One-to-one",
            description: "Each item points at one item of another collection, and each of those is pointed at by one item at most: the database enforces it.",
            icon: "link-2",
        }
    }

    fn adds_field_to_owner(&self) -> bool {
        true
    }

    fn plan(&self, req: &RelationRequest, snap: &Snapshot) -> ApiResult<Plan> {
        let name = named(&req.field, "field that holds the key")?;
        let owner = existing(snap, &req.collection)?;
        existing(snap, &req.related)?;
        let key = key_field(req, name)?;
        check_new_field(snap, &req.collection, &owner.fields, &key)?;
        let mut steps = vec![Step::AddField {
            collection: req.collection.clone(),
            sort: owner.fields.len() as i32,
            field: Box::new(key.clone()),
        }];
        steps.extend(inverse(snap, req, &key)?);
        Ok(Plan { steps })
    }
}
