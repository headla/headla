//! The structure of the sidebar (issue #280), as pure code: the groups of the management pages, the folders the collections are put in, which
//! of them are open, and what a click on a heading does to the remembered ones. The sidebar draws what this says.
//!
//! * **Content** holds the collections: those that are on their own first, then one folder for each name a collection gives as its group, in
//!   the order of the collections (their place in the sidebar, then their names). A project defines a folder by giving a collection its name.
//! * **Files** is no collection of the project: it has a section of its own after Content, shown to those who may read the files
//!   (issue #1847). A group or a place a project gave to `files` changes nothing here.
//! * The pages of daily work, Users and Activity, are entries of the sidebar after Content, under the heading Manage (group `MAIN`, issue
//!   #343). The pages that set the project up are in the Settings hub (`hub.rs`), each group under its own heading in the order of
//!   `components::navigation::groups` (issues #313, #360); each page says which group it is in (`nav/`). The sidebar has one entry,
//!   Settings, for them all.
//! * A group or a folder can be closed with its heading, and the sidebar remembers which are closed (per person). The group of the page
//!   that is open is opened whenever the person goes there, so the page is never hidden behind a closed heading. With the sidebar
//!   shown as icons only there are no headings, and everything is shown.

use crate::app::state::CollectionInfo;
use crate::features::files;
use crate::router::{Need, Route};

pub use crate::components::groups::{CONTENT, FILES, FILES_HEADING, GROUPS, MAIN, MAIN_HEADING};

/// The collections that are in one folder of the sidebar (`name` is None for those on their own).
#[derive(Debug, Clone, PartialEq)]
pub struct Folder<'a> {
    pub name: Option<&'a str>,
    pub collections: Vec<&'a CollectionInfo>,
}

/// The id of the heading of a folder (it cannot be the id of a group: it has a colon).
pub fn folder_id(name: &str) -> String {
    format!("folder:{name}")
}

/// The collections as the sidebar shows them under Content (never the files, issue #1847): those on their own first, then a folder for
/// each group name, in the order of the collections (their `sort`, then their titles without regard to case).
pub fn folders(collections: &[CollectionInfo]) -> Vec<Folder<'_>> {
    folders_of(collections.iter().filter(|c| c.of_project()).collect())
}

/// Every collection in the same order and folders, the files too: the list of the data model shows all of them (issue #1847).
pub fn folders_with_files(collections: &[CollectionInfo]) -> Vec<Folder<'_>> {
    folders_of(collections.iter().collect())
}

fn folders_of(mut sorted: Vec<&CollectionInfo>) -> Vec<Folder<'_>> {
    sorted.sort_by_key(|c| (c.sort, c.title().to_lowercase()));
    let mut out: Vec<Folder> = vec![Folder {
        name: None,
        collections: vec![],
    }];
    for c in sorted {
        let name = Some(c.group.trim()).filter(|g| !g.is_empty());
        match out.iter_mut().find(|f| f.name == name) {
            Some(folder) => folder.collections.push(c),
            None => out.push(Folder {
                name,
                collections: vec![c],
            }),
        }
    }
    out.retain(|f| !f.collections.is_empty());
    out
}

/// Is the heading `id` open: it is when it is not among the closed ones, and always when the sidebar shows icons only (it has no headings then).
pub fn is_open(closed: &[String], id: &str, icons_only: bool) -> bool {
    icons_only || !closed.iter().any(|c| c == id)
}

/// The closed headings after a click on `id`: it is closed when it was open and opened when it was closed.
pub fn toggled(closed: &[String], id: &str) -> Vec<String> {
    if closed.iter().any(|c| c == id) {
        closed.iter().filter(|c| *c != id).cloned().collect()
    } else {
        let mut next = closed.to_vec();
        next.push(id.to_string());
        next
    }
}

/// Does the sidebar have the Files section: for the people who may open the media library, by the same check as its page (issue #1847).
pub fn shows_files(may: impl Fn(&Need) -> bool) -> bool {
    may(&Route::Files(files::Route::Library).needs())
}

/// The headings the page `section` of the router (`content:articles` for a collection) is under: Content, and the folder of the collection.
pub fn headings_of(section: &str, collections: &[CollectionInfo]) -> Vec<String> {
    if section == FILES {
        return vec![FILES.to_string()];
    }
    let Some(c) = section
        .strip_prefix("content:")
        .and_then(|name| collections.iter().find(|c| c.name == name))
    else {
        return vec![];
    };
    let mut ids = vec![CONTENT.to_string()];
    if !c.group.trim().is_empty() {
        ids.push(folder_id(c.group.trim()));
    }
    ids
}

/// The closed headings after the person went to a page that is under `ids` (its group, and its folder): those are opened.
pub fn opened_for(closed: &[String], ids: &[String]) -> Vec<String> {
    closed
        .iter()
        .filter(|c| !ids.contains(c))
        .cloned()
        .collect()
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
