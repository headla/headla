//! The management pages: one module per page in this folder (`build.rs` lists them, so a new page is a new file and no list is
//! edited). Each page declares its entry (`pub static ENTRY`): its test id, label, icon, route, its group and its place (`order`); what a
//! person needs to use it is what its route needs (`Screen::needs`, issue #544). The pages of daily work (Users, Activity) are entries of
//! the sidebar itself (group `groups::MAIN`, issue #343); the pages that set the project up are the entries of the Settings hub (`hub.rs`), in the groups of `groups::GROUPS`,
//! and the sidebar has one entry, Settings, for those who may use any of them (issue #313).

use super::groups::{GROUPS, MAIN};
use crate::router::Route;

include!(concat!(env!("OUT_DIR"), "/nav.rs"));

/// One management page: an entry of the sidebar or of the Settings hub.
pub struct NavEntry {
    pub testid: &'static str,
    pub label: &'static str,
    /// The name of a Lucide icon and its size.
    pub icon: (&'static str, u32),
    pub route: fn() -> Route,
    /// The group of the hub the page is in (`groups::GROUPS`, issue #313), or `groups::MAIN` for an entry of the sidebar (issue #343).
    pub group: &'static str,
    /// The place of the page among the others: the sidebar and each group of the hub list their pages in this order.
    pub order: u32,
}

/// A page of the folder: what its module declares. Every module's `ENTRY` is one of these.
pub trait NavPage: Sync {
    /// The entry the module declares.
    fn entry(&self) -> &NavEntry;
}

impl NavPage for NavEntry {
    fn entry(&self) -> &NavEntry {
        self
    }
}

/// Every entry, in the order the pages declare (`order`).
pub fn all() -> Vec<&'static NavEntry> {
    let mut list: Vec<&'static NavEntry> = entries().into_iter().map(|p| p.entry()).collect();
    list.sort_by_key(|e| e.order);
    list
}

/// The entry with the test id `testid` (none: no page has it).
pub fn find(testid: &str) -> Option<&'static NavEntry> {
    all().into_iter().find(|e| e.testid == testid)
}

/// The entries a person may use, of the sidebar and of the hub: those whose page needs what `may` grants (issue #544).
pub fn allowed(may: impl Fn(&crate::router::Need) -> bool) -> Vec<&'static NavEntry> {
    all()
        .into_iter()
        .filter(|e| may(&(e.route)().needs()))
        .collect()
}

/// Of `entries`, those the sidebar shows itself (the pages of daily work, issue #343).
pub fn in_sidebar(entries: &[&'static NavEntry]) -> Vec<&'static NavEntry> {
    entries
        .iter()
        .filter(|e| e.group == MAIN)
        .copied()
        .collect()
}

/// The page the Settings entry of the sidebar opens: the first of `entries` in the order of the list of the hub (none: the person may use no
/// page of the hub, and the sidebar has no Settings entry).
pub fn first_allowed(entries: &[&'static NavEntry]) -> Option<&'static NavEntry> {
    GROUPS
        .iter()
        .find_map(|g| entries.iter().find(|e| e.group == g.id))
        .copied()
}

/// Is the page `section` one of the sidebar's own pages of daily work (its group is then open in the sidebar)?
pub fn is_daily(section: &str) -> bool {
    all()
        .into_iter()
        .any(|e| e.group == MAIN && (e.route)().section() == section)
}

/// The entry of the hub whose pages the section `section` of the router belongs to (none: it is not a page of the hub).
pub fn entry_of(section: &str) -> Option<&'static NavEntry> {
    all()
        .into_iter()
        .find(|e| e.group != MAIN && (e.route)().section() == section)
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
