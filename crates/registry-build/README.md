# headla-registry-build

A build-script helper that turns a folder of modules into a list. It uses only the Rust standard library and no
other Headla crate, so it can later be published by itself (see "Standalone crates" in `ARCHITECTURE.md`).

## What it does

A registry is a folder with one module per entry: `src/controls/text.rs`, `src/controls/number.rs`, and so on. Each
entry module has `pub static ENTRY`. A build script calls `run` with the registry folders, and the crate writes
`<name>.rs` into Cargo's `OUT_DIR`:

- a `pub mod` line for every entry, by `#[path]`, so the folder needs no `mod` lines;
- `fn entries()` with every entry, in name order (and `fn rules()` when a second trait is given).

The registry's `mod.rs` includes that file. Adding an entry is adding a file: no list, enum or match is edited.

The crate also has three registries of its own kind: `locales` (one `<tag>.ftl` file per language), `steps` (the
self-test steps, one module per step) and `styles` (joins a stylesheet from the files listed in `order.txt`; a line `<folder>/*` stands for the files of that folder that no
other line names, in name order).

It also writes a plain list of modules (`modules::generate_modules`): every file of a folder is a private module whose
public items are named one level up, with no `ENTRY` and no `entries()`. The server's environment variables are such a
folder (`crates/server/src/config/vars`), so a new variable is a new function or file and no list is edited.

## Use

In `build.rs`:

```rust,ignore
fn main() {
    headla_registry_build::run(&[headla_registry_build::Folder {
        name: "controls",
        dir: "src/presentation/controls",
        entry_trait: "crate::presentation::ControlSpec",
        rules_trait: None,
    }]);
}
```

In the registry's `mod.rs`:

```rust,ignore
include!(concat!(env!("OUT_DIR"), "/controls.rs"));
```

## Example

`examples/list_entries.rs` makes a folder with two entries and prints the generated list:

```sh
cargo run -p headla-registry-build --example list_entries
```

## Tests

`cargo test -p headla-registry-build` runs the unit tests next to each module (`*_tests.rs`).
