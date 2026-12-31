//! The keys a nested change names, checked before the change is planned (issue #1087): planning reads the links of one field after
//! another, so a wrong key in a later field, or in an item further down, would be refused only after those reads. The planner still
//! reads each key itself (`Named::read`), so this pass decides only when a wrong key is refused, never what is written.
//! The limits of a request are held here too, before the items they count are looked at, so a body of very many items costs no more than
//! the limits allow.

use super::super::row::payload;
use super::graph::{size_of, within_most_writes, Batch};
use super::link_reads::Named;
use super::nested_field;
use headla_access::checked_write;
use headla_core::model::relations;
use headla_core::*;
use serde_json::Value;

impl Batch {
    /// Refuse a key of another kind anywhere in `list`, writes of `coll` that need `privilege`. Each item is held to the rights its
    /// write needs before its keys are looked at, so the refusal says nothing of a collection or a field the caller may not write.
    pub(super) fn check_keys(&self, coll: &str, privilege: &str, list: &[&Value]) -> ApiResult<()> {
        let mut items = list.len();
        for data in list {
            self.check_item((coll, privilege), data, &mut items)?;
        }
        Ok(())
    }

    /// [`Self::check_keys`] of one item. `items` counts the items of the list and those found in them so far: each is a write of its own.
    fn check_item(
        &self,
        (coll, privilege): (&str, &str),
        data: &Value,
        items: &mut usize,
    ) -> ApiResult<()> {
        let c = self.writable(coll, privilege)?;
        let obj = payload(data)?;
        // Only the refusal is wanted here: a preset never holds an item to make or change, so it adds no key to look at.
        checked_write(&self.access, c, &self.caller, privilege, obj, self.now)?;
        for f in &c.fields {
            let Some(value) = obj.get(&f.field).filter(|v| nested_field(f, v)) else {
                continue;
            };
            let (Some(kind), Some(target)) = (relations::of(f), f.related_collection.as_deref())
            else {
                continue;
            };
            let n = kind
                .parse_nested(value)
                .map_err(|why| ApiError::field(f.field.as_str(), why))?;
            size_of(f, &n)?;
            *items += n.create.len() + n.update.len();
            within_most_writes(*items)?;
            Named::read(coll, f, &n)?;
            for item in &n.create {
                self.check_item((target, privileges::INSERT), item, items)?;
            }
            for item in &n.update {
                self.check_item((target, privileges::UPDATE), item, items)?;
            }
        }
        Ok(())
    }
}
