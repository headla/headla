//! Set right what a union merge left in the duplication baseline (issue #842): two `total:` lines, lines the other side
//! deleted, lines out of order. It finds the copies of the tree, writes the repaired baseline (see
//! `headla_arch::duplication::repair`) and checks it. It never adds an entry or raises the total, so a real new or grown
//! copy still fails, and the command then says so and exits with 1.
//!
//! `cargo run -p headla-arch --bin fix-duplication-baseline [<baseline file>]`; the default file is
//! `crates/arch/baselines/duplication.txt`. The build queue runs it after every merge of main in which both sides changed
//! the baseline, and again before the pull request merges when main moved during the final check, and commits the result.

use headla_arch::{baseline, duplication};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Repair the baseline file and check it against the copies of the tree.
fn run() -> Result<String, String> {
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| baseline::path("duplication"), Into::into);
    let found = duplication::find(&duplication::sources()?)?;
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let fixed = duplication::repair(&found, &text);
    if fixed != text {
        std::fs::write(&path, &fixed).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    duplication::check(&found, &fixed)?;
    let state = if fixed == text {
        "already right"
    } else {
        "repaired"
    };
    Ok(format!("{}: {state}", path.display()))
}
