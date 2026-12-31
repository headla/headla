//! SchemaService: relations made by a recipe (many-to-one, one-to-many, many-to-many), the SQL preview of a schema change, and
//! the order of the fields of a collection (issue #4). A relation runs as one transaction, so it is all there or not there at
//! all, and is recorded in the activity log; a preview checks everything an application checks and writes nothing.

use super::{checked_collection, NewCollection, SchemaService};
use crate::shared::crud::CrudService;
use headla_core::items::{told, told_each};
use headla_core::model::recipes::{self, Plan, RelationRequest, Step};
use headla_core::*;
use headla_db::{at_own_pace, plan_sql};

/// Give the relation fields of a plan the kind of key of the collections they point at: those already there, and those the plan makes
/// (a junction collection and the collections a relation adds). A link holds the keys of its collection (issue #286).
pub(super) fn link_plan_keys(plan: &mut Plan, snap: &Snapshot) {
    let mut made = std::collections::HashMap::new();
    for step in &plan.steps {
        if let Step::CreateCollection(c) = step {
            made.insert(c.collection.clone(), c.id_spec().key_kind());
        }
    }
    let kind_of = |n: &str| {
        made.get(n)
            .copied()
            .or_else(|| snap.collection(n).map(|c| c.id_spec().key_kind()))
    };
    for step in &mut plan.steps {
        match step {
            Step::CreateCollection(c) => set_link_keys(&mut c.fields, &kind_of),
            Step::AddField { field, .. } => {
                set_link_keys(std::slice::from_mut(field.as_mut()), &kind_of)
            }
            Step::OneToOne { .. } | Step::AddIndex { .. } | Step::OrderFields { .. } => {}
        }
    }
}

impl SchemaService {
    /// The plan of a relation of `kind`, or why there is none.
    fn plan_of(&self, snap: &Snapshot, kind: &str, req: &RelationRequest) -> ApiResult<Plan> {
        let recipe = recipes::kind(kind).ok_or_else(|| {
            ApiError::invalid_payload(format!(
                "There is no relation kind \"{kind}\".",
                kind = told(kind)
            ))
        })?;
        let mut plan = recipes::checked_plan(recipe, req, snap)?;
        link_plan_keys(&mut plan, snap);
        Ok(plan)
    }

    /// Make a relation: the collections it changes, in one transaction. Returns their names.
    pub async fn create_relation(
        &self,
        kind: &str,
        req: &RelationRequest,
        acc: &Caller,
    ) -> ApiResult<Vec<String>> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        let plan = self.plan_of(&a.snap, kind, req)?;
        self.refuse_required_on_items(&plan).await?;
        let audit = Audit::new(acc, "create", "relations", plan.label());
        self.apply_plan(plan, audit).await
    }

    /// Run `plan` with its activity entry, then refresh the cache and the row policies; the collections it changed.
    pub(super) async fn apply_plan(&self, plan: Plan, audit: Audit) -> ApiResult<Vec<String>> {
        let changed = plan.collections();
        self.save(|schema| async move { schema.apply_plan(&plan, audit).await })
            .await?;
        Ok(changed)
    }

    /// A required field has no value in the items a collection already holds, so it can not be added to one that has any.
    async fn refuse_required_on_items(&self, plan: &Plan) -> ApiResult<()> {
        for step in &plan.steps {
            let Step::AddField {
                collection, field, ..
            } = step
            else {
                continue;
            };
            if field.required && field.has_column() && self.items.has_items(collection).await? {
                return Err(ApiError::invalid_payload(format!(
                    "\"{collection}\" already has items, so \"{}\" can not be required: add it as optional, link the items, then make it required.",
                    field.field
                )));
            }
        }
        Ok(())
    }

    /// [`Self::refuse_required_on_items`] for the other parts of the schema service (the model import, issue #459).
    pub(super) async fn refuse_required(&self, plan: &Plan) -> ApiResult<()> {
        self.refuse_required_on_items(plan).await
    }

    /// The SQL a relation would run, with nothing run.
    pub async fn preview_relation(
        &self,
        kind: &str,
        req: &RelationRequest,
        acc: &Caller,
    ) -> ApiResult<Vec<String>> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        Ok(plan_sql(&self.plan_of(&a.snap, kind, req)?))
    }

    /// The plan that turns the many-to-one `field` of `coll` into a one-to-one, or why it can not be done: the field has to be a
    /// many-to-one. Needs `update` on `headla:schema`. [`Self::refuse_shared_targets`] is the check of the items.
    async fn conversion(
        &self,
        (coll, field): (&str, &str),
        alias: Option<&str>,
        acc: &Caller,
    ) -> ApiResult<Plan> {
        let a = self.require(acc, "headla:schema", "update").await?;
        recipes::o2o::convert(&a.snap, (coll, field), alias)
    }

    /// No target may be linked by two items through `field`: the items are listed, the constraint is not added.
    async fn refuse_shared_targets(&self, (coll, field): (&str, &str)) -> ApiResult<()> {
        let twice = self.schema.duplicate_links(coll, field).await?;
        if twice.is_empty() {
            return Ok(());
        }
        let list: Vec<String> = twice
            .iter()
            .take(20)
            .map(|(target, items)| {
                let items: Vec<String> = items.iter().map(|i| i.to_string()).collect();
                format!("{field} {target} is held by items {}", told_each(&items))
            })
            .collect();
        let more = twice.len().saturating_sub(20);
        let rest = if more > 0 {
            format!(" and {more} more targets")
        } else {
            String::new()
        };
        Err(ApiError::conflict(format!(
            "\"{coll}.{field}\" can not be one-to-one while items share a target: {}{rest}. Change or clear those links first.",
            list.join("; ")
        )))
    }

    /// Turn a many-to-one into a one-to-one in one transaction; returns the collections it changed. The check reads the whole collection,
    /// so like the change itself it takes the time it needs (issue #1603).
    pub async fn convert_to_one_to_one(
        &self,
        (coll, field): (&str, &str),
        alias: Option<&str>,
        acc: &Caller,
    ) -> ApiResult<Vec<String>> {
        let plan = self.conversion((coll, field), alias, acc).await?;
        at_own_pace(self.refuse_shared_targets((coll, field))).await?;
        let audit = Audit::new(acc, "update", "relations", plan.label());
        self.apply_plan(plan, audit).await
    }

    /// The SQL the conversion would run (after the same checks), with nothing run. Here the check has the time limit of a request.
    pub async fn preview_one_to_one(
        &self,
        (coll, field): (&str, &str),
        alias: Option<&str>,
        acc: &Caller,
    ) -> ApiResult<Vec<String>> {
        let sql = plan_sql(&self.conversion((coll, field), alias, acc).await?);
        self.refuse_shared_targets((coll, field)).await?;
        Ok(sql)
    }

    /// The SQL a new collection would run, with nothing run.
    pub async fn preview_collection(
        &self,
        new: NewCollection,
        acc: &Caller,
    ) -> ApiResult<Vec<String>> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        let c = checked_collection(&a.snap, new)?;
        Ok(step_sql(Step::CreateCollection(c)))
    }

    /// The SQL a new field would run, with nothing run.
    pub async fn preview_field(
        &self,
        coll: &str,
        f: Field,
        acc: &Caller,
    ) -> ApiResult<Vec<String>> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        let (field, sort) = self.checked_new_field(&a, coll, f).await?;
        Ok(step_sql(Step::AddField {
            collection: coll.to_string(),
            field: Box::new(field),
            sort,
        }))
    }

    /// Put the fields of `coll` in this order. It must name every field of the collection once.
    pub async fn reorder_fields(
        &self,
        coll: &str,
        order: &[String],
        acc: &Caller,
    ) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "update").await?;
        names_every_field(a.collection(coll).ok_or_else(ApiError::forbidden)?, order)?;
        let audit = Audit::new(acc, "update", "fields", coll);
        self.schema.reorder_fields(coll, order, audit).await?;
        self.written().await;
        Ok(())
    }
}

/// The SQL of a plan of one step.
fn step_sql(step: Step) -> Vec<String> {
    plan_sql(&Plan { steps: vec![step] })
}

/// Does `order` name every field of `c` once? What is wrong otherwise.
fn names_every_field(c: &Collection, order: &[String]) -> ApiResult<()> {
    let mut have: Vec<&str> = c.fields.iter().map(|f| f.field.as_str()).collect();
    let mut asked: Vec<&str> = order.iter().map(String::as_str).collect();
    have.sort_unstable();
    asked.sort_unstable();
    if have != asked {
        return Err(ApiError::invalid_payload(
            "The order has to name every field of the collection once.",
        ));
    }
    Ok(())
}
