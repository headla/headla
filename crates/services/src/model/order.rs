//! The order of the collections (issue #490): the list of the data model and the sidebar are put in the order a person drags them
//! into, and a collection that is dropped beside another one is in that one's folder. One request names every collection once; the
//! places are stored in one transaction, so the order is all there or not there at all, and one activity entry records it.

use super::patch::{check_group, check_sort};
use super::SchemaService;
use crate::shared::crud::CrudService;
use headla_access::model_view;
use headla_core::*;

/// A collection of the new order, and the folder it is in from now on (None: its folder stays; empty: no folder).
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub collection: String,
    pub group: Option<String>,
}

/// The collections with their new place (the position in the order) and folder. `order` has to name every collection in `seen` (the
/// ones the caller may see) once and nothing else; a collection the caller cannot see keeps its own place in `have`, and the error
/// does not say that such a collection exists.
fn placed(have: &[Collection], seen: &[String], order: &[Place]) -> ApiResult<Vec<Collection>> {
    let mut want: Vec<&str> = seen.iter().map(String::as_str).collect();
    let mut asked: Vec<&str> = order.iter().map(|p| p.collection.as_str()).collect();
    want.sort_unstable();
    asked.sort_unstable();
    if want != asked {
        return Err(ApiError::invalid_payload(
            "The order has to name every collection once.",
        ));
    }
    let mut next = order.iter();
    let mut out = Vec::with_capacity(have.len());
    for (n, held) in have.iter().enumerate() {
        let mut c = held.clone();
        if seen.contains(&held.collection) {
            let place = next.next().ok_or_else(ApiError::forbidden)?;
            c = have
                .iter()
                .find(|h| h.collection == place.collection)
                .cloned()
                .ok_or_else(ApiError::forbidden)?;
            if let Some(group) = &place.group {
                c.group = check_group(group)?;
            }
        }
        c.sort = check_sort(n as i64)?;
        out.push(c);
    }
    Ok(out)
}

impl SchemaService {
    /// Put the collections in this order (it has to name every collection once), each in the folder it names.
    pub async fn order_collections(&self, order: &[Place], acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "update").await?;
        let seen: Vec<String> = model_view(&a, acc)
            .into_iter()
            .map(|c| c.collection.clone())
            .collect();
        let changed = placed(&a.snap.collections, &seen, order)?;
        let audit = Audit::new(acc, "update", "collections", "order");
        self.schema.order_collections(&changed, audit).await?;
        self.written().await;
        Ok(())
    }
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
