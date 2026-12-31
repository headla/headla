//! Route rules: each feature of the admin owns its routes. `features/<domain>/routes.rs` implements
//! `Screen` for the feature's own `Route`, and the `routes!` list of `admin/src/router.rs` has one line
//! for the feature, so a new page edits one feature and a new feature adds one line. Every page says what a
//! person needs to use it (`Screen::needs`, issue #544): the trait gives no default, and every feature writes it.

/// The signature every feature writes for what its pages need.
const NEEDS: &str = "fn needs(&self) -> Need";

/// The text of `source` without its comments (`//` to the end of a line), so a doc line that names the signature does not count.
fn code_of(source: &str) -> String {
    source
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The features (folders of `admin/src/features`) that have no `routes.rs` with `impl Screen for Route`,
/// whose routes do not say what their pages need, or that the `routes!` list of the router does not name.
/// `features` are (name, text of its `routes.rs`, when it has one).
pub fn features_without_routes(features: &[(String, Option<String>)], router: &str) -> Vec<String> {
    let mut out = vec![];
    for (name, routes) in features {
        let code = routes.as_deref().map(code_of);
        match code {
            None => out.push(format!("{name}: no routes.rs")),
            Some(text) if !text.contains("impl Screen for Route") => {
                out.push(format!("{name}: routes.rs does not implement Screen"))
            }
            Some(text) if !text.contains(NEEDS) => out.push(format!(
                "{name}: routes.rs does not say what its pages need (`fn needs`)"
            )),
            Some(_) => {}
        }
        if !router.contains(&format!("({name})")) {
            out.push(format!("{name}: not in the routes! list of router.rs"));
        }
    }
    out
}

/// Problems of the `Screen` trait in the text of `router.rs`: `needs` must be declared with no default body, so the compiler refuses a
/// page that does not say what it needs (issue #544). None when the declaration is right; a router with no `pub trait Screen` (renamed,
/// moved or made private) is a problem too, so the check cannot pass on nothing.
pub fn screen_needs_problem(router: &str) -> Option<String> {
    let code = code_of(router);
    let Some(start) = code.find("pub trait Screen") else {
        return Some("router.rs has no Screen trait".into());
    };
    let body = &code[start..];
    let end = body.find("\n}").unwrap_or(body.len());
    let screen = &body[..end];
    if screen.contains(&format!("{NEEDS};")) {
        None
    } else if screen.contains(NEEDS) {
        Some("Screen::needs has a default body: a page could leave out what it needs".into())
    } else {
        Some("Screen has no `fn needs(&self) -> Need;`".into())
    }
}
