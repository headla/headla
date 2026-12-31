//! What the caller may do with one item (issue #555): the grant on the collection first, then the row policies of the item, as the
//! database applies them to a write (a lock in a rolled-back transaction for a change; for a delete, the DELETE policies read
//! from the catalog and checked by a plain read of the row), so nothing is written and no delete action runs. The admin uses it
//! to show an item that a row policy lets the person read and not change as read-only, where the abilities alone would offer Save.

use super::ItemService;
use crate::shared::crud::CrudService;
use headla_core::items::told;
use headla_core::*;

impl ItemService {
    /// May the caller use `privilege` (`update` or `delete`) on the item `id` of `coll`? A collection that is not there is refused, as a
    /// read of it is; any other privilege is a bad query.
    pub async fn may(
        &self,
        coll: &str,
        id: Key,
        privilege: &str,
        caller: &Caller,
    ) -> ApiResult<bool> {
        let a = self.access().await?;
        a.collection(coll).ok_or_else(ApiError::forbidden)?;
        if !matches!(privilege, "update" | "delete") {
            return Err(ApiError::invalid_query(format!(
                "\"{privilege}\" is not a right of an item: ask for \"update\" or \"delete\".",
                privilege = told(privilege)
            )));
        }
        if !a.can(caller, coll, privilege) {
            return Ok(false);
        }
        if privilege == "update" {
            self.items.can_update(caller, coll, id).await
        } else {
            self.items.can_delete(caller, coll, id).await
        }
    }
}
