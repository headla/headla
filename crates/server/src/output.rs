//! What the commands say in the terminal. `println!` and `eprintln!` panic when nobody reads the output any more, as after
//! `headla serve | head`, and would end a start, a reset or a stop in the middle (issues #1721 and #1813). Clippy refuses them in this crate.

use std::fmt::Display;
use std::io::Write;

/// Write `line` to the standard output. A closed output is no error: the line is for a person who has gone.
pub fn say(line: impl Display) {
    let _ = writeln!(std::io::stdout(), "{line}");
}

/// Write `line`, a warning or an error, to the standard error, in the same way.
pub fn warn(line: impl Display) {
    let _ = writeln!(std::io::stderr(), "{line}");
}
