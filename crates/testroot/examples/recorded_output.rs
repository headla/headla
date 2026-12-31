//! Use the three helpers of `headla-testroot` outside a test.
//!
//! - [`headla_testroot::manifest_dir`] finds the crate folder: the value Cargo sets when the program runs wins
//!   over the one it was built with.
//! - [`headla_testroot::recorded::compare`] holds new output to a recorded copy and names the first line that
//!   differs.
//! - [`headla_testroot::watchdog::finishes_within`] ends the run when work loops forever.
//!
//! Run it with `cargo run -p headla-testroot --example recorded_output`.

use headla_testroot::recorded::compare;
use headla_testroot::watchdog::finishes_within;
use headla_testroot::{from_running, manifest_dir};

fn main() {
    let folder = manifest_dir(env!("CARGO_MANIFEST_DIR"));
    println!("crate folder: {}", folder.display());
    let fallback = from_running(None, "/built/crates/demo");
    println!("folder when Cargo sets none: {}", fallback.display());

    let recorded = "name: Ada\nrole: editor\n";
    match compare(recorded, "name: Ada\nrole: editor\n", 2) {
        Ok(()) => println!("same output: passes"),
        Err(e) => println!("same output: {e}"),
    }
    match compare(recorded, "name: Ada\nrole: admin\n", 2) {
        Ok(()) => println!("changed output: passes"),
        Err(e) => println!("changed output: {e}"),
    }

    finishes_within(5, "a short sum", || {
        let total: u64 = (1..=10).sum();
        println!("work done in time: the sum is {total}");
    });
}
