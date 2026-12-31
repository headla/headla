//! The admin as a visitor gets it: what has to be downloaded (WebAssembly, JavaScript and CSS, compressed with `gzip -9` as a
//! reverse proxy would send them) and how long a cold browser takes to paint the sign-in page.

use super::http::Api;
use super::{number, Measured};
use crate::driver::Admin;
use std::io::Write;
use std::process::{Command, Stdio};

/// The files a page asks for: every `/admin/…` path with a script, style, WebAssembly or font extension in the page or the script
/// that starts it, each once, in the order they appear.
pub fn assets_of(texts: &[&str]) -> Vec<String> {
    let mut found: Vec<String> = vec![];
    for text in texts {
        for part in text.split(['"', '\'']) {
            let known = [".js", ".css", ".wasm", ".woff2"]
                .iter()
                .any(|e| part.ends_with(e));
            if part.starts_with("/admin/") && known && !found.iter().any(|f| f == part) {
                found.push(part.to_string());
            }
        }
    }
    found
}

/// The size of `bytes` after `gzip -9`, or why it could not be worked out.
pub fn gzip_size(bytes: &[u8]) -> Result<u64, String> {
    let mut child = Command::new("gzip")
        .args(["-9", "-n", "-c"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("gzip is not available: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("gzip has no input")?;
    let data = bytes.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&data));
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let _ = writer.join();
    Ok(out.stdout.len() as u64)
}

fn kb(bytes: u64) -> f64 {
    bytes as f64 / 1024.0
}

/// The sizes of what the admin downloads: the WebAssembly, the CSS, the scripts and the total, compressed.
pub async fn sizes(api: &Api) -> Result<Vec<Measured>, String> {
    let index = api.call("GET", "/admin/", None).await;
    let boot = api.call("GET", "/admin/boot.js", None).await;
    let (index_text, boot_text) = (
        String::from_utf8_lossy(&index.bytes),
        String::from_utf8_lossy(&boot.bytes),
    );
    let mut paths = vec!["/admin/".to_string()];
    paths.extend(assets_of(&[&index_text, &boot_text]));
    let (mut wasm, mut css, mut js, mut total) = (0, 0, 0, 0);
    for path in &paths {
        let a = api.call("GET", path, None).await;
        if !a.ok() {
            return Err(format!("the admin file {path} gave {}", a.status));
        }
        let size = if path.ends_with(".woff2") {
            a.bytes.len() as u64
        } else {
            gzip_size(&a.bytes)?
        };
        total += size;
        match path.rsplit('.').next() {
            Some("wasm") => wasm += size,
            Some("css") => css += size,
            Some("js") => js += size,
            _ => {}
        }
    }
    if wasm == 0 || css == 0 {
        return Err(
            "the admin has no WebAssembly or no CSS to measure (was it built into this binary?)"
                .into(),
        );
    }
    Ok(vec![
        number(
            "admin_wasm_gz_kb",
            "Admin WebAssembly, gzip",
            "KB",
            kb(wasm),
        ),
        number("admin_css_gz_kb", "Admin CSS, gzip", "KB", kb(css)),
        number("admin_js_gz_kb", "Admin JavaScript, gzip", "KB", kb(js)),
        number(
            "admin_total_gz_kb",
            "Admin download in all, gzip",
            "KB",
            kb(total),
        ),
    ])
}

/// How long a cold headless browser takes to paint the sign-in page: the first contentful paint, and until the card with the
/// form is there. Needs Chromium (`HEADLA_CHROMIUM`); an error when there is none.
pub async fn paint(base: &str) -> Result<Vec<Measured>, String> {
    let page = Admin::open(base).await?;
    let result = async {
        page.wait("[data-testid=login-card]").await?;
        let ready: f64 = page.eval("performance.now()").await?;
        let fcp: f64 = page
            .eval("(performance.getEntriesByName('first-contentful-paint')[0] || {startTime: -1}).startTime")
            .await?;
        if fcp < 0.0 {
            return Err("the browser reported no first contentful paint".to_string());
        }
        Ok(vec![
            number("first_paint_ms", "Admin first contentful paint (cold)", "ms", fcp),
            number("sign_in_ready_ms", "Admin sign-in form ready (cold)", "ms", ready),
        ])
    }
    .await;
    page.close().await;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_a_page_and_its_boot_script_are_found_once_each() {
        let html = r#"<link rel="stylesheet" href="/admin/headla.css"><link rel="icon" href="/admin/brand/mark.svg">
            <link rel="preload" href="/admin/fonts/InterVariable.woff2"><script type="module" src="/admin/boot.js"></script>"#;
        let boot = r#"import init from "/admin/headla_admin.js"; init({ module_or_path: "/admin/headla_admin_bg.wasm" }); import "/admin/headla.css";"#;
        assert_eq!(
            assets_of(&[html, boot]),
            [
                "/admin/headla.css",
                "/admin/fonts/InterVariable.woff2",
                "/admin/boot.js",
                "/admin/headla_admin.js",
                "/admin/headla_admin_bg.wasm"
            ]
        );
        assert!(assets_of(&["nothing here", "/elsewhere/x.js"]).is_empty());
    }

    #[test]
    fn gzip_makes_repeated_text_much_smaller_and_empty_input_small() {
        let text = "headla ".repeat(5000);
        let size = gzip_size(text.as_bytes()).unwrap_or(u64::MAX);
        assert!(size < 500, "{size}");
        assert!(gzip_size(b"").unwrap_or(u64::MAX) < 40);
    }
}
