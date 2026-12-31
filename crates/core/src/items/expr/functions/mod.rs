//! The functions an expression can call (issue #95): one module per function in this folder, each with `pub static ENTRY` of a
//! type that implements [`ExprFunction`]. The list is generated from the folder (`headla-registry-build`), so a new function is a
//! new file. A function reads and writes plain JSON values: the expression engine stays behind `super::Expression`.

use crate::registry::{Entry, Registry};
use serde_json::Value;
use std::sync::OnceLock;

/// What a call sees besides its arguments.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Seconds since 1970 (UTC) at which the evaluation happens: what `now()` answers.
    pub now: i64,
}

/// One function of the expression language.
pub trait ExprFunction: Entry {
    /// How it is written, for the help of the editor (`round(number, digits)`).
    fn signature(&self) -> &'static str;

    /// One sentence that says what it answers.
    fn about(&self) -> &'static str;

    /// Does the same call give another answer at another moment? The check of a formula runs at one moment, so what it sees of such a
    /// call says nothing of a later one.
    fn asks_for_the_time(&self) -> bool {
        false
    }

    /// The answer for these arguments, or the reason they do not fit (a sentence for a person who writes a formula).
    fn call(&self, args: &[Value], at: Moment) -> Result<Value, String>;
}

include!(concat!(env!("OUT_DIR"), "/expr_functions.rs"));

/// The built-in functions as one shared registry.
pub fn shared() -> &'static Registry<dyn ExprFunction> {
    static SHARED: OnceLock<Registry<dyn ExprFunction>> = OnceLock::new();
    SHARED.get_or_init(|| Registry::new(entries()))
}
