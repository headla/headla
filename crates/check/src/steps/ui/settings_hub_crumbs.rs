//! The breadcrumb rule of the `settings-hub` step (issues #354 and #436): a page's crumbs are judged by where they lead, not by their text.
//! A crumb that leads to Project settings (`/admin/settings`) or to the page the sidebar's Settings entry opens is a fault, unless the page
//! sits under that address (a child of Project settings may lead back to it). Each page also has the number of crumb links it is meant to
//! have, so a stray crumb on any page is found. A file of its own because `settings_hub.rs` with this rule would pass 300 lines.

use crate::driver::Admin;

/// Where the crumb links of the page lead, how many breadcrumb rows it draws (a row may hold only unlinked crumbs) and where the
/// sidebar's Settings entry leads (empty when the entry is not shown).
const LINKS: &str = "({ crumbs: [...document.querySelectorAll('main [data-testid=breadcrumbs] a')].map(a => a.getAttribute('href') ?? ''), \
    rows: document.querySelectorAll('main [data-testid=breadcrumbs]').length, \
    hub: document.querySelector('[data-testid=nav-hub]')?.getAttribute('href') ?? '' })";

/// The address Project settings opens at.
const PROJECT_SETTINGS: &str = "/admin/settings";

#[derive(serde::Deserialize)]
struct Links {
    crumbs: Vec<String>,
    rows: usize,
    hub: String,
}

/// Read the crumbs of the open page `path` and judge them; `want` is the number of crumb links the page has.
pub(crate) async fn check(a: &Admin, path: &str, want: usize) -> Result<(), String> {
    if want > 0 {
        a.wait("main [data-testid=breadcrumbs] a").await.map_err(|e| format!("{path}: no crumb link ({e})"))?;
    }
    let links: Links = a.eval(LINKS).await?;
    match fault(path, &links.crumbs, links.rows, &links.hub, want) {
        Some(f) => Err(f),
        None => Ok(()),
    }
}

/// The address an href names: no origin, query, fragment or trailing slash.
fn address(href: &str) -> &str {
    let path = href.find("://").map_or(href, |i| href[i + 3..].find('/').map_or("/", |j| &href[i + 3 + j..]));
    let path = path.split(['?', '#']).next().unwrap_or_default();
    match path.trim_end_matches('/') {
        "" => "/",
        p => p,
    }
}

/// What is wrong with the crumbs of page `path`: the crumbs that lead to Project settings or to the hub's address (`hub`) from a page that
/// is not under it, a count of crumb links other than `want`, and any breadcrumb row (`rows`) on a page meant to have none (`want` 0).
/// `None` when the crumbs are right.
fn fault(path: &str, crumbs: &[String], rows: usize, hub: &str, want: usize) -> Option<String> {
    let page = address(path);
    let banned = [PROJECT_SETTINGS, address(hub)];
    let stray: Vec<&str> = crumbs
        .iter()
        .map(|c| address(c))
        .filter(|c| banned.iter().any(|b| *b != "/" && c == b && !page.starts_with(&format!("{b}/"))))
        .collect();
    let mut out = vec![];
    if !stray.is_empty() {
        out.push(format!("crumbs lead to {stray:?}, a page this one is not under"));
    }
    if crumbs.len() != want {
        out.push(format!("{} crumb links where {want} belong", crumbs.len()));
    }
    if want == 0 && rows > 0 {
        out.push(format!("{rows} breadcrumb row where none belongs"));
    }
    (!out.is_empty()).then(|| format!("{path}: {}", out.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    // The closest test would be one in `settings_hub.rs`, which has none and is at 300 lines; the rule is a function of its own here.
    fn hrefs(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_crumb_to_project_settings_fails_whatever_its_label() {
        // Issue #354: the crumb of API tokens led to Project settings; its text does not matter, only its address.
        let f = fault("/admin/tokens", &hrefs(&["/admin/settings"]), 1, "/admin/model", 1);
        assert!(f.is_some_and(|f| f.contains("/admin/settings")));
        // The same address written with an origin, a query or a trailing slash.
        for h in ["https://cms.example/admin/settings/", "/admin/settings?tab=general", "/admin/settings#mail"] {
            assert!(fault("/admin/roles", &hrefs(&[h]), 1, "/admin/model", 1).is_some(), "{h}");
        }
    }

    #[test]
    fn a_child_of_project_settings_may_lead_back_to_it() {
        assert_eq!(fault("/admin/settings/mail", &hrefs(&["/admin/settings"]), 1, "/admin/model", 1), None);
        // A sibling whose address only starts with the same letters is no child.
        assert!(fault("/admin/settings-old", &hrefs(&["/admin/settings"]), 1, "/admin/model", 1).is_some());
    }

    #[test]
    fn a_crumb_to_the_hub_fails_unless_the_page_is_under_it() {
        assert!(fault("/admin/users/new", &hrefs(&["/admin/model"]), 1, "/admin/model", 1).is_some());
        assert_eq!(fault("/admin/model/articles", &hrefs(&["/admin/model"]), 1, "/admin/model", 1), None);
        // No Settings entry shown: no hub address to judge against, and the root is never one.
        assert_eq!(fault("/admin/users/new", &hrefs(&["/admin/users"]), 1, "", 1), None);
    }

    #[test]
    fn every_page_has_the_crumb_links_it_is_meant_to() {
        assert_eq!(fault("/admin/webhooks", &[], 0, "/admin/model", 0), None);
        let stray = fault("/admin/webhooks", &hrefs(&["/admin/jobs"]), 1, "/admin/model", 0);
        assert!(stray.is_some_and(|f| f.contains("1 crumb links where 0 belong")));
        assert!(fault("/admin/roles/1", &[], 0, "/admin/model", 1).is_some());
        // Issue #385: a page meant to have no crumbs has no breadcrumb row either, even one whose crumbs are plain text with no link.
        let unlinked = fault("/admin/tokens", &[], 1, "/admin/model", 0);
        assert!(unlinked.is_some_and(|f| f.contains("1 breadcrumb row where none belongs")));
    }
}
