//! What a caller may name by an old key (issue #1429): a renamed collection or field answers to its old key only for a caller who may use it.

use crate::columns::covers;
use crate::enforcer::Access;
use crate::model_view::USES;
use headla_core::model::aliases::Use;
use headla_core::*;

impl Access {
    /// May `caller` make this use of the collection `coll`, or of its `field`? A read needs the right to read the field, a write the right
    /// to read it or the one the write needs; the items of a collection need any right on them. The routes of the model name what the model
    /// view shows the caller, and to a request that changes the model also what the caller may change that way (issue #743).
    pub fn may_name(&self, caller: &Caller, makes: Use, coll: &str, field: Option<&str>) -> bool {
        let any = |of: &[&str], object: &str| of.iter().any(|p| self.can(caller, object, p));
        let model = match makes {
            Use::Model(needed) => any(&[privileges::SELECT, needed], "headla:schema"),
            Use::Read | Use::Write(_) => false,
        };
        let Some(field) = field else {
            return match makes {
                Use::Model(_) => model || any(&USES, coll),
                Use::Read | Use::Write(_) => any(&PRIVILEGES, coll),
            };
        };
        let holds = |p: &str| covers(self, caller, (coll, p), field);
        match makes {
            Use::Read => holds(privileges::SELECT),
            Use::Write(needed) => holds(privileges::SELECT) || holds(needed),
            Use::Model(_) => model || USES.iter().any(|p| holds(p)),
        }
    }
}

#[cfg(test)]
#[path = "named_tests.rs"]
mod tests;
