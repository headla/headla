//! Which reads change with the time alone (issue #1166): their filter names `now` or `today`, or a row policy that decides which rows
//! the caller sees does. The answer to such a read is never kept in the cache: it would still show rows whose time is over.

use crate::enforcer::Access;
use headla_core::items::variables::names_a_variable;
use headla_core::*;
use std::collections::BTreeSet;

impl Access {
    /// Can the answer to `q` on `coll` change for `caller` although nobody writes anything? A read may go through every relation
    /// (expanded fields, a filter, a search, a rule about a related item), so the policies of each collection that relations lead to
    /// count too. A superuser meets no policy; only the filter counts then.
    pub fn moves_with_time(&self, caller: &Caller, coll: &str, q: &Query) -> bool {
        let filtered = q
            .filter
            .as_ref()
            .is_some_and(|f| names_a_variable(f, |variable| variable.moves_with_time()));
        filtered || (!caller.superuser && self.meets_a_moving_policy(caller, coll))
    }

    fn meets_a_moving_policy(&self, caller: &Caller, coll: &str) -> bool {
        let moving: BTreeSet<&str> = self
            .snap
            .row_policies
            .iter()
            .filter(|p| p.privilege == "select" && caller.holds_grants_of(&p.role_id, "select"))
            .filter(|p| p.moves_with_time() && p.is_in_force(&self.snap.grants))
            .map(|p| p.collection.as_str())
            .collect();
        !moving.is_empty() && !self.reached_from(coll).is_disjoint(&moving)
    }

    /// `coll` and every collection its relations lead to, through any number of them.
    fn reached_from<'a>(&'a self, coll: &'a str) -> BTreeSet<&'a str> {
        let mut reached = BTreeSet::new();
        let mut next = vec![coll];
        while let Some(name) = next.pop() {
            // Each collection is looked at once, so relations that lead back end here.
            if reached.insert(name) {
                let fields = self
                    .snap
                    .collection(name)
                    .into_iter()
                    .flat_map(|c| &c.fields);
                next.extend(fields.flat_map(|f| {
                    [&f.related_collection, &f.junction_collection]
                        .into_iter()
                        .flatten()
                        .map(String::as_str)
                }));
            }
        }
        reached
    }
}

#[cfg(test)]
#[path = "moments_tests.rs"]
mod tests;
