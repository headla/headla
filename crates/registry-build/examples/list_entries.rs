//! Write the entry list of a small registry folder and print it.
//!
//! A registry is a folder with one module per entry. This example makes such a folder in the system's temporary
//! folder, with two entries, and calls [`headla_registry_build::generate`] the way a build script calls
//! [`headla_registry_build::run`]: the printed text is what the registry's `mod.rs` would include.
//!
//! Run it with `cargo run -p headla-registry-build --example list_entries`.

use headla_registry_build::{generate, Folder};
use std::fs;
use std::path::Path;

fn main() -> Result<(), String> {
    let root = std::env::temp_dir().join(format!("registry-example-{}", std::process::id()));
    let shown = show(&root);
    fs::remove_dir_all(&root).ok();
    shown
}

/// Makes the folder `root/src/shapes` with two entries, generates its list into `root/out` and prints it.
fn show(root: &Path) -> Result<(), String> {
    let dir = root.join("src/shapes");
    let out = root.join("out");
    for folder in [&dir, &out] {
        fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    }
    for name in ["circle", "square"] {
        let entry = "pub static ENTRY: super::Shape = super::Shape;\n";
        fs::write(dir.join(format!("{name}.rs")), entry).map_err(|e| e.to_string())?;
    }
    let shapes = Folder {
        name: "shapes",
        dir: "src/shapes",
        entry_trait: "crate::shapes::ShapeSpec",
        rules_trait: None,
    };
    generate(root, &out, &[shapes])?;
    let text = fs::read_to_string(out.join("shapes.rs")).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}
