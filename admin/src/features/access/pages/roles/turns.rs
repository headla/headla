//! The changes of one cell of the Access table run one after the other, in the order the person asked for them (issue #1350): a save of the
//! side panel goes on when the panel is closed, so a Remove access or another level may be asked for while it runs. Each change reads the
//! row policies the server holds when its turn comes, because the one before it may have made or removed some.

use super::level::policies_of;
use crate::app::state::{oneshot, AppState, Receiver};
use crate::features::access::api as access_api;
use headla_wire::access::GrantBody;
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;

/// The cell a change is about.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct CellKey {
    pub role: String,
    pub collection: String,
    pub privilege: String,
}

impl CellKey {
    /// The cell a grant belongs to.
    pub fn of(grant: &GrantBody) -> CellKey {
        CellKey {
            role: grant.role.clone(),
            collection: grant.collection.clone(),
            privilege: grant.privilege.clone(),
        }
    }
}

thread_local! {
    /// The end of the last change asked for in each cell. It outlives the page, as the changes do.
    static LAST: RefCell<HashMap<CellKey, Receiver<()>>> = RefCell::default();
}

/// Run `change` once every change asked for before it in the same cell has ended. Other cells do not wait.
pub async fn in_turn<T>(cell: &CellKey, change: impl Future<Output = T>) -> T {
    // The next change waits until this sender goes, also when this change is dropped half-way.
    let (_running, ended) = oneshot::<()>();
    let before = LAST.with_borrow_mut(|last| last.insert(cell.clone(), ended));
    if let Some(before) = before {
        before.await;
    }
    change.await
}

/// The row policies the server holds for the cell now.
pub async fn held_policies(st: AppState, cell: &CellKey) -> Result<Vec<i64>, String> {
    let all = access_api::policies(st).await?;
    let held = policies_of(&all, &cell.role, &cell.collection, &cell.privilege);
    Ok(held.iter().map(|p| p.id).collect())
}

#[cfg(test)]
#[path = "turns_tests.rs"]
mod tests;
