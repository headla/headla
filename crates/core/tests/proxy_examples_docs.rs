//! Whoever sets up a proxy as the guides show sends the files of the admin compressed, and nothing else (issue #2025): an answer of the
//! API can hold a secret beside a text the caller chose, and its compressed size then lets a listener guess the secret (BREACH).
//!
//! The closest tests are `a_server_waits_30_seconds_and_the_docs_name_every_limit` in `crates/api/src/http/edge.rs`, which holds the same
//! examples to the time limits of the server and knows each of them by its page, while this rule has to find an example on any page; and
//! `connections_docs.rs`, which is at 298 lines and cannot take it.

// `rs_files` of the shared helpers is not used here.
#[allow(dead_code)]
mod docs_common;

use docs_common::{read, root};
use std::path::PathBuf;

/// What the admin is made of that shrinks, as the server names it. JSON is left out: it is what the API answers with.
const TYPES: [&str; 4] = [
    "text/javascript",
    "text/css",
    "image/svg+xml",
    "application/wasm",
];

/// The README and every page of `docs/`, folders included.
fn pages() -> Vec<PathBuf> {
    let mut pages = vec![root().join("README.md")];
    let mut folders = vec![root().join("docs")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                pages.push(path);
            }
        }
    }
    pages
}

/// The code blocks of a page that forward to Headla.
fn examples(page: &str) -> Vec<&str> {
    let blocks = page.split("```").skip(1).step_by(2);
    blocks
        .filter(|b| b.contains("reverse_proxy ") || b.contains("proxy_pass "))
        .collect()
}

/// Each directive of an example with the blocks it stands in, outermost first. A directive that opens a block is told without its brace.
fn directives(example: &str) -> Vec<(Vec<&str>, &str)> {
    let mut within = Vec::new();
    let mut found = Vec::new();
    for line in example.lines().map(str::trim) {
        if line == "}" {
            within.pop();
        } else if let Some(opened) = line.strip_suffix('{') {
            found.push((within.clone(), opened.trim()));
            within.push(opened.trim());
        } else if !line.is_empty() && !line.starts_with('#') {
            found.push((within.clone(), line.trim_end_matches(';')));
        }
    }
    found
}

/// What is wrong with the compression of an example, or nothing.
fn faults(example: &str) -> Vec<String> {
    let all = directives(example);
    let nginx = example.contains("proxy_pass ");
    // The blocks or directives that compress, and the types each of them names.
    let mut places: Vec<(&str, Vec<&str>)> = Vec::new();
    for (within, directive) in &all {
        if nginx && *directive == "gzip on" {
            let place = within.last().copied().unwrap_or("the whole server");
            let types = all.iter().filter(|(w, _)| w == within);
            let types = types.filter_map(|(_, d)| d.strip_prefix("gzip_types "));
            places.push((place, types.flat_map(str::split_whitespace).collect()));
        } else if !nginx && directive.split(' ').next() == Some("encode") {
            let types = all.iter().filter(|(w, _)| w.contains(directive));
            let types = types.filter_map(|(_, d)| d.strip_prefix("header Content-Type "));
            places.push((directive, types.map(|t| t.trim_end_matches('*')).collect()));
        }
    }
    let mut faults = Vec::new();
    if places.is_empty() {
        faults.push("nothing is compressed".to_string());
    }
    for (place, types) in places {
        let admin = if nginx {
            place == "location /admin/"
        } else {
            place.starts_with("encode /admin/* ")
        };
        if !admin {
            faults.push(format!("compressed outside /admin/: {place}"));
        }
        if types != TYPES {
            faults.push(format!("the types of {place}: {types:?}"));
        }
    }
    // The settings of the whole nginx can compress every site; Ubuntu's do.
    let off = |(within, d): &(Vec<&str>, &str)| {
        *d == "gzip off" && within.last().is_some_and(|w| *w == "location /")
    };
    if nginx && !all.iter().any(off) {
        faults.push("location / keeps the compression of the whole nginx".to_string());
    }
    faults
}

#[test]
fn every_proxy_example_compresses_the_admin_and_nothing_else() {
    let (mut caddy, mut nginx) = (0, 0);
    for page in pages() {
        let text = std::fs::read_to_string(&page).expect("a page");
        for example in examples(&text) {
            let none = Vec::<String>::new();
            assert_eq!(faults(example), none, "{}: {example}", page.display());
            if example.contains("proxy_pass ") {
                nginx += 1;
            } else {
                caddy += 1;
            }
        }
    }
    assert!(caddy >= 2 && nginx >= 1, "{caddy} for Caddy, {nginx} nginx");
}

/// A type that the server does not send would compress nothing.
#[test]
fn the_types_of_the_examples_are_those_the_server_sends() {
    let server = read("crates/server/src/web.rs");
    for kind in TYPES {
        assert!(server.contains(&format!("=> \"{kind}")), "{kind}");
    }
}

#[test]
fn a_planted_example_that_compresses_too_much_or_too_little_is_found() {
    let types = TYPES
        .map(|t| format!("header Content-Type {t}*\n"))
        .concat();
    let caddy = |path: &str, types: &str| {
        format!("a.example {{\nencode {path}gzip {{\nmatch {{\n{types}}}\n}}\nreverse_proxy b\n}}")
    };
    assert_eq!(faults(&caddy("/admin/* ", &types)).len(), 0);
    assert_eq!(faults("a.example {\nreverse_proxy b\n}").len(), 1);
    assert_eq!(faults(&caddy("", &types)).len(), 1, "every path");
    assert_eq!(faults(&caddy("/* ", &types)).len(), 1, "every path");
    assert_eq!(faults(&caddy("/admin/* ", "")).len(), 1, "no type");
    let json = format!("{types}header Content-Type application/json*\n");
    assert_eq!(faults(&caddy("/admin/* ", &json)).len(), 1, "JSON");
    let second = caddy("/admin/* ", &types).replace("reverse_proxy", "encode gzip\nreverse_proxy");
    assert_eq!(faults(&second).len(), 2, "a second one for every path");

    let nginx = |rest: &str, admin: &str| {
        format!("server {{\n{rest}location / {{\ngzip off;\nproxy_pass b;\nlocation /admin/ {{\nproxy_pass b;\n{admin}}}\n}}\n}}")
    };
    let on = format!("gzip on;\ngzip_types {};\n", TYPES.join(" "));
    assert_eq!(faults(&nginx("", &on)).len(), 0);
    assert_eq!(faults(&nginx("", "")).len(), 1, "nothing compressed");
    assert_eq!(faults(&nginx("", "gzip on;\n")).len(), 1, "HTML only");
    assert_eq!(faults(&nginx(&on, &on)).len(), 1, "the whole server");
    let kept = nginx("", &on).replace("gzip off;\n", "");
    assert_eq!(faults(&kept).len(), 1, "the settings of the whole nginx");
}
