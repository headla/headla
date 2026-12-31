//! The actions of a form rule: one module per action in this folder, each with `pub static ENTRY` of a type that implements
//! [`RuleAction`]. The list is generated from the folder (`headla-registry-build`), so a new action is a new file.

use super::{Form, Rule};
use crate::model::Field;
use crate::registry::{Entry, Registry};
use serde_json::Value;
use std::sync::OnceLock;

/// What a condition came to: an empty field can leave it unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Truth {
    Yes,
    No,
    Unknown,
}

/// When in the work of `evaluate` an action runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Before the values of the item are final: right after the formula of its own field, if it has one. The rule sees what the formulas and
    /// rules of the fields it reads gave, and the formulas that read its field see what it gives (`order.rs`).
    Before,
    /// After all of them, on the values the item will have.
    After,
}

/// What one kind of rule does.
pub trait RuleAction: Entry {
    /// The name in the rule builder.
    fn label(&self) -> &'static str;

    /// One sentence that says what the rule does.
    fn about(&self) -> &'static str;

    /// Does the rule give a value (the expression in `Rule::value`)?
    fn needs_value(&self) -> bool {
        false
    }

    /// Does the rule say a message when it refuses (`Rule::message`)?
    fn needs_message(&self) -> bool {
        false
    }

    /// Is the rule judged on the value the item itself holds for the field? A field without a column (the links of a one-to-many
    /// or many-to-many) never has one there, so such a rule cannot be set on it. A lock is not such a rule: on a field without a
    /// column it is judged by the links there are (`on_write_with_links`).
    fn reads_own_value(&self) -> bool {
        false
    }

    /// When it runs.
    fn phase(&self) -> Phase {
        Phase::After
    }

    /// Do its work on the form: `truth` is what the condition came to, `value` what the rule's value gave
    /// (worked out only while the condition holds).
    fn apply(
        &self,
        field: &Field,
        rule: &Rule,
        truth: Truth,
        value: Option<Value>,
        form: &mut Form,
    );
}

include!(concat!(env!("OUT_DIR"), "/rule_actions.rs"));

/// The built-in actions as one shared registry.
pub fn shared() -> &'static Registry<dyn RuleAction> {
    static SHARED: OnceLock<Registry<dyn RuleAction>> = OnceLock::new();
    SHARED.get_or_init(|| Registry::new(entries()))
}

/// Is a rule of this action judged on a value of its own that `field` never holds (a field without a column)? The one place that
/// says so: `fits` and the check of a data model change both ask it.
pub fn lacks_own_value(action: &dyn RuleAction, field: &Field) -> bool {
    action.reads_own_value() && !field.has_column()
}

/// Does a rule of this action give a value to a field that takes none (the key, a link to a person, the links to other items)? The
/// other half of the rule: `fits` and the check of a data model change both ask it.
pub fn lacks_value_to_give(action: &dyn RuleAction, field: &Field) -> bool {
    action.needs_value() && !field.takes_worked_out_value()
}

/// Can `field` have a rule of this action? The check of a data model change refuses the others, with the two halves above.
pub fn fits(action: &dyn RuleAction, field: &Field) -> bool {
    !lacks_own_value(action, field) && !lacks_value_to_give(action, field)
}

/// The actions a rule of `field` can have, in the order of the registry (issue #1425): what the Rules tab offers.
pub fn offered(field: &Field) -> Vec<&'static dyn RuleAction> {
    let all = shared().all().iter().copied();
    all.filter(|a| fits(*a, field)).collect()
}
