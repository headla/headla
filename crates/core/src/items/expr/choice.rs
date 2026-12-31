//! `if(condition, then, otherwise)` as the parser reads it: a function gets all its arguments worked out, so a call of `if` is written
//! with the choice of the language, `c ? a : b`, which works out only the branch it takes (issue #1238).
//!
//! The registry's `if` still stands on both sides of that choice. In `if(c, true, false)` it refuses a condition that is no yes or no,
//! and around the whole it makes the answer a value like that of every function: a double, never a whole number of the engine.

use super::lex::callable;

/// The calls of `if` that are open while the reader walks a formula.
#[derive(Default)]
pub(super) struct Choices {
    /// Where the name of a call of `if` starts, until its bracket is read.
    named: Option<usize>,
    /// One for each open bracket, the outermost first; None for a bracket that is not of an `if`.
    open: Vec<Option<Choice>>,
    /// Leave every call of `if` as it is.
    off: bool,
}

impl Choices {
    /// For a text that people read: a call of `if` stays the call they wrote.
    pub(super) fn off() -> Self {
        Choices {
            off: true,
            ..Choices::default()
        }
    }

    /// A call of `if` starts at this byte of the text written so far; its bracket is the next operator.
    pub(super) fn begins(&mut self, start: usize) {
        self.named = (!self.off).then_some(start);
    }

    /// Write one operator, bracket or comma behind `out`. The bracket that closes an `if` with three values makes it a choice.
    pub(super) fn write(&mut self, c: char, out: &mut String) {
        if "([{".contains(c) {
            let cuts = vec![out.len()];
            let named = self.named.take();
            self.open.push(named.map(|start| Choice { start, cuts }));
        } else if ")]}".contains(c) {
            if let Some(choice) = self.open.pop().flatten() {
                choice.close(out);
            }
        } else if c == ',' {
            if let Some(Some(choice)) = self.open.last_mut() {
                choice.cuts.push(out.len());
            }
        }
        out.push(c);
    }
}

/// One call of `if`, as places in the text written so far.
struct Choice {
    start: usize,
    /// The opening bracket and the commas of the call.
    cuts: Vec<usize>,
}

impl Choice {
    /// Write the call anew, up to its closing bracket. One with another number of values stays, and the function refuses it.
    fn close(&self, out: &mut String) {
        let [bracket, first, second] = self.cuts[..] else {
            return;
        };
        let condition = &out[bracket + 1..first];
        let then = &out[first + 1..second];
        let otherwise = &out[second + 1..];
        let name = callable("if");
        // The brackets keep a value that is half a choice (`a ? b`) from becoming a part of this one.
        let lazy = format!(
            "{name}(true, {name}({condition}, true, false) ? ({then}) : ({otherwise}), null"
        );
        out.replace_range(self.start.., &lazy);
    }
}
