//! Layer rules over the real tree (no SQL in `api`, no HTTP in `services`, a pure `core`, the
//! environment read only in `server/src/config`) and on planted violations.

use headla_arch::layers::{
    admin_with_browser_calls, admin_with_server_rules, api_with_sql, components_reaching_up,
    core_with_io, env_reads, features_used_deeply, loose_under_components, services_with_http,
};
use headla_arch::source_scan::rust_sources;

fn file(path: &str, text: &str) -> (String, String) {
    (path.to_string(), text.to_string())
}

#[test]
fn api_names_no_sql() {
    assert_eq!(api_with_sql(&rust_sources()), Vec::<String>::new());
}

#[test]
fn services_name_no_http_and_no_query() {
    assert_eq!(services_with_http(&rust_sources()), Vec::<String>::new());
}

#[test]
fn core_names_no_runtime_database_or_environment() {
    assert_eq!(core_with_io(&rust_sources()), Vec::<String>::new());
}

#[test]
fn the_environment_is_read_only_in_the_server_config() {
    assert_eq!(env_reads(&rust_sources()), Vec::<String>::new());
}

#[test]
fn a_planted_query_in_api_is_found() {
    let found = api_with_sql(&[
        file(
            "crates/api/src/controllers/x.rs",
            "use sqlx::PgPool;\nuse headla_db::Thing;\n",
        ),
        file(
            "crates/api/src/controllers/y.rs",
            "// sqlx::query is not allowed here\nfn f() {}\n",
        ),
        file("crates/services/src/z.rs", "use sqlx::PgPool;\n"),
    ]);
    assert_eq!(
        found,
        vec![
            "crates/api/src/controllers/x.rs: sqlx::",
            "crates/api/src/controllers/x.rs: headla_db::"
        ]
    );
}

#[test]
fn planted_http_and_a_query_in_services_are_found() {
    let found = services_with_http(&[
        file("crates/services/src/a.rs", "use axum::http::StatusCode;\n"),
        file(
            "crates/services/src/b.rs",
            "let _ = sqlx::query_as::<_, T>(\"x\");\n",
        ),
        file(
            "crates/services/src/c.rs",
            "let name = \"my_axum::thing\";\n",
        ),
    ]);
    assert_eq!(
        found,
        vec![
            "crates/services/src/a.rs: axum::",
            "crates/services/src/b.rs: sqlx::query"
        ]
    );
}

#[test]
fn planted_io_in_core_is_found_but_a_longer_name_is_not() {
    let found = core_with_io(&[
        file(
            "crates/core/src/a.rs",
            "let home = std::env::var(\"HOME\");\n",
        ),
        file("crates/core/src/b.rs", "tokio::spawn(async {});\n"),
        file("crates/core/src/c.rs", "name.starts_with(\"_sqlx\")\n"),
    ]);
    assert_eq!(
        found,
        vec![
            "crates/core/src/a.rs: std::env",
            "crates/core/src/b.rs: tokio::"
        ]
    );
}

#[test]
fn a_planted_environment_read_outside_the_config_is_found() {
    let found = env_reads(&[
        file("crates/server/src/config.rs", "std::env::var(\"A\")\n"),
        file("crates/server/src/config/more.rs", "std::env::var(\"B\")\n"),
        file(
            "crates/server/src/serve.rs",
            "use std::env;\nlet _ = env::var(\"C\");\n",
        ),
        file("crates/db/tests/x.rs", "let _ = std::env::var_os(\"D\");\n"),
        file("crates/check/src/env.rs", "std::env::var(\"E\")\n"),
        file("crates/check/src/runner.rs", "std::env::var(\"F\")\n"),
        file("crates/testkit/src/lib.rs", "std::env::var(\"G\")\n"),
        file("crates/testroot/src/lib.rs", "std::env::var_os(\"I\")\n"),
        file("crates/server/build.rs", "std::env::var(\"H\")\n"),
        file("crates/api/src/ok.rs", "let environment = 1;\n"),
        // The log library reads `RUST_LOG` by itself (issue #1380).
        file(
            "crates/server/src/logging.rs",
            "let f = EnvFilter::try_from_default_env();\n",
        ),
        file("crates/server/src/more.rs", "EnvFilter::from_env(\"J\");\n"),
        file("crates/server/src/pwned.rs", "Config::from_env();\n"),
        file(
            "crates/registry-build/src/lib.rs",
            "std::env::var(\"OUT_DIR\")\n",
        ),
    ]);
    assert_eq!(
        found,
        vec![
            "crates/server/src/serve.rs",
            "crates/check/src/runner.rs",
            "crates/server/src/logging.rs",
            "crates/server/src/more.rs",
        ]
    );
}

#[test]
fn the_admin_calls_no_server_rules() {
    assert_eq!(
        admin_with_server_rules(&rust_sources()),
        Vec::<String>::new()
    );
}

#[test]
fn a_planted_call_of_a_server_rule_in_the_admin_is_found() {
    let found = admin_with_server_rules(&[
        file(
            "admin/src/pages/a.rs",
            "let r = controls::rules_shared();\n",
        ),
        file(
            "admin/src/pages/b.rs",
            "// check_field is for the server\nlet x = 1;\n",
        ),
        file("crates/services/src/c.rs", "check_field(&f)?;\n"),
    ]);
    assert_eq!(found, vec!["admin/src/pages/a.rs: rules_shared"]);
}

#[test]
fn the_browser_is_called_only_in_the_platform_layer_of_the_admin() {
    assert_eq!(
        admin_with_browser_calls(&rust_sources()),
        Vec::<String>::new(),
        "web_sys, js_sys and wasm_bindgen are named only in admin/src/platform (there is no baseline for this rule)"
    );
}

#[test]
fn planted_browser_calls_outside_the_platform_layer_are_found() {
    let found = admin_with_browser_calls(&[
        file("admin/src/pages/a.rs", "let w = web_sys::window();\n"),
        file("admin/src/components/b.rs", "use wasm_bindgen::JsCast;\n"),
        file(
            "admin/src/components/c.rs",
            "let t = js_sys::Date::now();\n",
        ),
        file("admin/src/platform/dom.rs", "let w = web_sys::window();\n"),
        file(
            "admin/src/pages/d.rs",
            "// web_sys::window is for the platform\nlet x = 1;\n",
        ),
        file("crates/server/src/e.rs", "use web_sys::Window;\n"),
    ]);
    assert_eq!(
        found,
        vec![
            "admin/src/pages/a.rs",
            "admin/src/components/b.rs",
            "admin/src/components/c.rs"
        ]
    );
}

#[test]
fn nothing_but_mod_rs_and_the_groups_sits_directly_under_the_components() {
    let dir = headla_arch::source_scan::root().join("admin/src/components");
    let mut entries: Vec<(String, bool)> = std::fs::read_dir(dir)
        .map(|d| {
            d.flatten()
                .map(|e| {
                    (
                        e.file_name().to_string_lossy().into_owned(),
                        e.path().is_dir(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    entries.sort();
    let loose = loose_under_components(&entries);
    assert!(
        loose.is_empty(),
        "move into a group (inputs, overlays, navigation, data, feedback, icons): {loose:?}"
    );
    assert_eq!(entries.len(), 7, "mod.rs and the six groups: {entries:?}");
}

#[test]
fn a_planted_component_directly_under_components_is_found() {
    let entries: Vec<(String, bool)> = [
        ("mod.rs", false),
        ("inputs", true),
        ("data", true),
        ("alert.rs", false),
        ("widgets", true),
        ("icons.rs", false),
        ("inputs.rs", false),
    ]
    .iter()
    .map(|(n, d)| (n.to_string(), *d))
    .collect();
    assert_eq!(
        loose_under_components(&entries),
        vec!["alert.rs", "widgets", "icons.rs", "inputs.rs"]
    );
}

#[test]
fn components_import_no_feature_no_api_and_no_app_state() {
    // No baseline: the rule is met, so no file lists offenders (issue #182).
    assert_eq!(
        components_reaching_up(&rust_sources()),
        Vec::<String>::new()
    );
}

#[test]
fn a_feature_uses_another_only_through_its_mod_rs() {
    assert_eq!(features_used_deeply(&rust_sources()), Vec::<String>::new());
}

#[test]
fn planted_imports_that_reach_up_or_into_a_feature_are_found() {
    let up = components_reaching_up(&[
        file(
            "admin/src/components/inputs/a.rs",
            "use crate::app::state::AppState;\nuse crate::api;\n",
        ),
        file(
            "admin/src/components/inputs/b.rs",
            "use crate::features::items::ItemPage;\n",
        ),
        file(
            "admin/src/components/inputs/c.rs",
            "use crate::components::icons;\n",
        ),
        file("admin/src/pages/d.rs", "use crate::api;\n"),
    ]);
    assert_eq!(
        up,
        vec![
            "admin/src/components/inputs/a.rs: crate::api",
            "admin/src/components/inputs/a.rs: crate::app::state",
            "admin/src/components/inputs/b.rs: crate::features",
        ]
    );
    let deep = features_used_deeply(&[
        file("admin/src/features/users/pages/x.rs", "use crate::features::activity::pages::activity::ActivityList;\nuse crate::features::activity::ActivityList;\nuse crate::features::activity::api as activity_api;\nuse crate::features::users::pages::y;\n"),
        file("admin/src/app/routes.rs", "use crate::features::{access, jobs};\nlet p = crate::features::model::api::collections;\n"),
    ]);
    assert_eq!(
        deep,
        vec![
            "admin/src/app/routes.rs: crate::features::model::api::",
            "admin/src/features/users/pages/x.rs: crate::features::activity::pages::",
        ]
    );
}
