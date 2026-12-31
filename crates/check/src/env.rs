//! The environment of the self-test runner, read in one place: `HEADLA_CHROMIUM` and its arguments, the pictures
//! (`HEADLA_SCREENSHOT_*`), and the switches of a run (`HEADLA_CHECK_*`). The runner is a tool, not
//! the product: the server reads its own environment in `server/src/config`, and the runner asks it for the database address and the demo
//! password (`headla::Config`), which can come from a file. The benchmark (`bench/`) reads `HEADLA_BENCH_*`.

/// Set for a process that runs one shard of a self-test (issue #1062): the number of the shard.
pub const SHARD: &str = "HEADLA_CHECK_SHARD";

/// The folder a server keeps its files in, which a shard gets one of its own of.
pub const FILES_DIR: &str = "HEADLA_FILES_DIR";

/// The value of a variable, as `std::env::var` gives it.
pub fn get(name: &str) -> Result<String, std::env::VarError> {
    std::env::var(name)
}

/// Where a picture a step takes for a review goes: `HEADLA_CHECK_SHOTS/<name>.png`. None (no picture) unless the run names a
/// folder, so a plain run of the self-test writes nothing in the folder it runs in (issue #431).
pub fn review_shot(name: &str) -> Option<std::path::PathBuf> {
    get("HEADLA_CHECK_SHOTS")
        .ok()
        .filter(|dir| !dir.trim().is_empty())
        .map(|dir| std::path::Path::new(&dir).join(format!("{name}.png")))
}
