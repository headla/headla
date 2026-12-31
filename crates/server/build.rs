//! Builds the web admin (the `admin` crate, Dioxus) for wasm32, runs
//! wasm-bindgen on it, and generates a Rust file that embeds every admin file
//! in the `headla` binary. Only `cargo build` is needed; no extra tools.
//! The nested build uses `target/admin-wasm` inside the one workspace target
//! directory, so it never waits on the outer build's lock.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    link_reproducibly();
    let crate_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    // The workspace root (this crate lives in crates/server).
    let root = crate_dir.join("../..");
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    for p in [
        "admin/src",
        "admin/assets",
        "admin/locales",
        "admin/styles",
        "admin/Cargo.toml",
        "crates/core/src",
        "Cargo.lock",
        "Cargo.toml",
    ] {
        println!("cargo:rerun-if-changed={}", root.join(p).display());
    }
    // The environment variables outside `Config`: one file per domain in src/config/vars, each named by the build (#297).
    headla_registry_build::modules::generate_modules(&crate_dir, &out, "vars", "src/config/vars")
        .unwrap_or_else(|e| panic!("the environment variables: {e}"));
    println!(
        "cargo:rerun-if-changed={}",
        crate_dir.join("src/config/vars").display()
    );
    let wasm = build_wasm(&root);
    let dist = out.join("admin");
    bindgen(&wasm, &dist);
    // Static files (index.html, styles, font) live in admin/assets.
    copy_dir(&root.join("admin/assets"), &dist);
    // The stylesheet is joined from admin/styles (tokens per theme, base, components, features).
    let css = headla_registry_build::styles::join(&root.join("admin/styles"))
        .unwrap_or_else(|e| panic!("the stylesheet of the admin: {e}"));
    fs::write(dist.join("headla.css"), css).expect("write headla.css");
    write_table(&dist, &out.join("admin_files.rs"));
}

/// Two builds of one commit give the same `headla.exe` (issue #1100): without `/Brepro` the MSVC linker writes the time of the
/// link into the header. With it the header holds a hash of the content. The other linkers write no time and do not know it.
fn link_reproducibly() {
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/Brepro");
    }
}

/// The profile of the admin build, in the workspace `Cargo.toml`: built for size, not speed
/// (issue #451; `crates/arch/tests/build_profile.rs` holds it).
const ADMIN_PROFILE: &str = "admin-wasm";

/// `cargo build -p headla-admin` for wasm32 in `target/admin-wasm`: inside the one
/// workspace target directory, but its own lock, so it never waits on this build.
fn build_wasm(root: &Path) -> PathBuf {
    let target_root = env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target"));
    let wasm_target_dir = target_root.join("admin-wasm");
    let mut cmd = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    cmd.current_dir(root)
        .args([
            "build",
            "-p",
            "headla-admin",
            "--lib",
            "--profile",
            ADMIN_PROFILE,
        ])
        .args(["--target", "wasm32-unknown-unknown", "--target-dir"])
        .arg(&wasm_target_dir);
    for var in [
        "CARGO_TARGET_DIR",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTFLAGS",
        "CARGO_BUILD_RUSTFLAGS",
        "CARGO_BUILD_TARGET",
        "RUSTC_WORKSPACE_WRAPPER",
        "CARGO_PRIMARY_PACKAGE",
    ] {
        cmd.env_remove(var);
    }
    // Coverage tools (cargo-llvm-cov) instrument the host build through these
    // variables; the wasm32 target has no profiler runtime, so they must not
    // reach the admin build.
    for (var, _) in env::vars() {
        if is_instrumentation_var(&var) {
            cmd.env_remove(var);
        }
    }
    let status = cmd
        .status()
        .expect("could not start cargo to build the web admin");
    if !status.success() {
        panic!(
            "building the web admin for wasm32 failed (see the errors above). It needs the \
             wasm32-unknown-unknown target: `rustup target add wasm32-unknown-unknown`."
        );
    }
    wasm_target_dir
        .join("wasm32-unknown-unknown")
        .join(ADMIN_PROFILE)
        .join("headla_admin.wasm")
}

/// Variables a coverage run (cargo-llvm-cov) sets to instrument the host build.
fn is_instrumentation_var(name: &str) -> bool {
    name == "RUSTC_WRAPPER"
        || name == "RUSTDOCFLAGS"
        || name == "LLVM_PROFILE_FILE"
        || name.starts_with("CARGO_LLVM_COV")
        || name.starts_with("__CARGO_LLVM_COV")
        || (name.starts_with("CARGO_TARGET_") && name.ends_with("_RUSTFLAGS"))
}

/// wasm-bindgen (as a library) into `dist`.
fn bindgen(wasm: &Path, dist: &Path) {
    let _ = fs::remove_dir_all(dist);
    fs::create_dir_all(dist).expect("create admin output folder");
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(wasm)
        .web(true)
        .expect("wasm-bindgen web target")
        .typescript(false)
        .out_name("headla_admin")
        .generate(dist)
        .expect("wasm-bindgen failed on the web admin");
}

/// The Rust table of every embedded file.
fn write_table(dist: &Path, to: &Path) {
    let mut files = vec![];
    collect(dist, dist, &mut files);
    files.sort();
    let mut code = String::from("/// Every file of the web admin, embedded at build time.\npub static ADMIN_FILES: &[(&str, &[u8])] = &[\n");
    for (rel, abs) in &files {
        code.push_str(&format!("    ({rel:?}, include_bytes!({abs:?})),\n"));
    }
    code.push_str("];\n");
    fs::write(to, code).expect("write admin_files.rs");
}

fn copy_dir(from: &Path, to: &Path) {
    let Ok(entries) = fs::read_dir(from) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let target = to.join(e.file_name());
        if p.is_dir() {
            fs::create_dir_all(&target).expect("create folder");
            copy_dir(&p, &target);
        } else {
            fs::copy(&p, &target).expect("copy admin asset");
        }
    }
}

fn collect(root: &Path, dir: &Path, files: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(root, &p, files);
        } else {
            let rel = p
                .strip_prefix(root)
                .expect("inside root")
                .to_string_lossy()
                .replace('\\', "/");
            files.push((rel, p.to_string_lossy().into_owned()));
        }
    }
}
