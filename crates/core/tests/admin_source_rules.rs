//! More ASVS 5.0.0 requirements of the admin held by a test (issue #87): no other origin, browser
//! storage, no clobbered globals. See `asvs_source_rules.rs`.

#[path = "../../arch/src/source_scan.rs"]
mod source_scan;

use source_scan::{admin_sources, files, root, with};
use std::fs;

/// V14.2.3: sensitive data is not sent to untrusted parties. The admin loads nothing from another
/// origin: its page, its script, its styles and its code name no address but its own and the SVG
/// namespace, and its Content-Security-Policy allows no other origin.
#[test]
fn the_admin_loads_nothing_from_another_origin() {
    let namespaces = ["http://www.w3.org/2000/svg", "http://www.w3.org/1999/xlink"];
    for (path, text) in files("admin/assets", &["html", "js", "css"]) {
        let mut rest = text.as_str();
        while let Some(at) = rest.find("http") {
            let tail = &rest[at..];
            if tail.starts_with("http://") || tail.starts_with("https://") {
                let url: String = tail
                    .chars()
                    .take_while(|c| !c.is_whitespace() && !"\"')>".contains(*c))
                    .collect();
                assert!(namespaces.contains(&url.as_str()), "{path} names {url}");
            }
            rest = &tail[4..];
        }
        assert!(
            !text.contains("url(//") && !text.contains("src=\"//") && !text.contains("href=\"//"),
            "{path}"
        );
    }
    let index = fs::read_to_string(root().join("admin/assets/index.html")).unwrap_or_default();
    assert!(
        !index.contains("<script>") && !index.contains("<script type=\"text/javascript\">"),
        "no inline script"
    );
    let web = fs::read_to_string(root().join("crates/server/src/web.rs")).unwrap_or_default();
    let csp = web.lines().find(|l| l.contains("CSP")).unwrap_or_default();
    assert!(
        csp.contains("CSP") && !web.contains("http://") && !web.contains("https://"),
        "the policy names no origin: {csp}"
    );
}

/// V14.3.3: browser storage holds no sensitive data. It is used in one file (the platform layer, `storage.rs`), for layout settings and the
/// colours a person used last in the Colour control (#246), kept by `state/prefs.rs` (and by the table's state, which `TableHost` gives the same key) under a key with the user id, and for the choices of the look, the language and the time zone that the account
/// has not answered yet (#1804, `state/choices/page.rs`), forgotten at sign-out; no token, password or code is ever put in it (the refresh token is an `HttpOnly`
/// cookie, the access token lives in memory).
#[test]
fn browser_storage_holds_layout_settings_only() {
    let sources = admin_sources();
    for needle in ["local_storage", "set_item"] {
        assert_eq!(
            with(&sources, needle),
            ["admin/src/platform/storage.rs"],
            "{needle}"
        );
    }
    assert!(
        with(&sources, "session_storage").is_empty(),
        "session storage is not used"
    );
    for (path, text) in &sources {
        for (n, line) in text.lines().enumerate() {
            if line.contains("prefs::save(")
                || line.contains("prefs::load(")
                || line.contains("storage::set_json(")
                || line.contains("storage::get_json(")
            {
                let lower = line.to_lowercase();
                assert!(
                    !lower.contains("token")
                        && !lower.contains("password")
                        && !lower.contains("secret"),
                    "{path}:{}: {line}",
                    n + 1
                );
            }
        }
    }
    let saved: Vec<String> = sources
        .iter()
        .filter(|(p, t)| {
            // `prefs.rs` is the wrapper the others write through; the table's state writes through `storage` itself.
            t.contains("prefs::save(")
                || (t.contains("storage::set_json(") && !p.ends_with("state/prefs.rs"))
        })
        .map(|(p, _)| p.clone())
        .collect();
    assert_eq!(
        saved.len(),
        5,
        "only the layout, the table columns, the closed groups of the sidebar, the colours used last and the unanswered choices of the look, the language and the zone are saved: {saved:?}"
    );
    let prefs = fs::read_to_string(root().join("admin/src/app/state/prefs.rs")).unwrap_or_default();
    assert!(!prefs.to_lowercase().contains("token") && !prefs.to_lowercase().contains("password"));
}

/// V3.2.3: DOM clobbering is avoided. The page's script sets no global, and no admin code writes a
/// property on `window`, `document` or `globalThis`.
#[test]
fn the_admin_sets_no_global_and_clobbers_no_name_on_the_document() {
    let boot = fs::read_to_string(root().join("admin/assets/boot.js")).unwrap_or_default();
    let code: String = boot
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    for global in ["window.", "document.", "globalThis.", "var ", "self."] {
        assert!(!code.contains(global), "boot.js uses {global}");
    }
    assert_eq!(
        code.matches("import ").count(),
        1,
        "one import and one call: {code}"
    );
    for (path, text) in admin_sources() {
        for target in ["window", "document", "global"] {
            let pattern = format!("Reflect::set(&{target}");
            assert!(
                !text.contains(&pattern),
                "{path} sets a property on {target}"
            );
            assert!(!text.contains(&format!("Reflect::set({target}")), "{path}");
        }
        assert!(
            !text.contains("js_sys::eval") && !text.contains("Function::new_with_args"),
            "{path} evaluates code"
        );
    }
}
