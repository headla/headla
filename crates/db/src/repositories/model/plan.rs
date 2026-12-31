//! A plan of the schema (the steps of a relation recipe) as SQL text, for the preview, and as one transaction, to apply it.
//! Both are made from the same statements (`collections::create_sql`, `fields::add_sql`), so the preview shows what runs.

use super::{collections, fields};
use crate::repositories::items::revision_write::triggers_sql;
use crate::{rls, Tx};
use headla_core::model::recipes::{Plan, Step};
use headla_core::ApiResult;

/// The statements of one step: the table or column, its foreign keys, and for a new table the triggers for the items that go
/// and the row-level security that secures it. What is only recorded in Headla's own tables is not SQL a person needs to read.
fn step_sql(step: &Step) -> Vec<String> {
    match step {
        Step::CreateCollection(c) => {
            let mut out = vec![collections::create_sql(c)];
            out.extend(super::indexes::collection_sql(c));
            out.extend(triggers_sql(&c.collection));
            out.extend(rls::secure_table_sql(&c.collection));
            out
        }
        Step::AddField {
            collection, field, ..
        } => fields::add_sql(collection, field),
        Step::OneToOne { collection, field } => fields::one_to_one_sql(collection, field),
        Step::AddIndex { collection, index } => vec![super::indexes::index_sql(collection, index)],
        // Only the order of the rows that describe the fields: no SQL a person needs to read.
        Step::OrderFields { .. } => vec![],
    }
}

/// The SQL the plan runs, in order.
pub fn sql(plan: &Plan) -> Vec<String> {
    plan.steps.iter().flat_map(step_sql).collect()
}

/// Run the steps in the caller's transaction, in order.
pub(crate) async fn apply(tx: &mut Tx, plan: &Plan) -> ApiResult<()> {
    for step in &plan.steps {
        match step {
            Step::CreateCollection(c) => collections::create(tx, c).await?,
            Step::AddField {
                collection,
                field,
                sort,
            } => fields::add(tx, collection, field, None, *sort).await?,
            Step::OneToOne { collection, field } => {
                fields::one_to_one(tx, collection, field).await?
            }
            Step::AddIndex { collection, index } => {
                super::indexes::add(tx, collection, index).await?
            }
            Step::OrderFields { collection, order } => {
                fields::reorder(tx, collection, order).await?
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
