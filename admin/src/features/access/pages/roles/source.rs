//! What a cell of the Access table says about a base or an access policy that has a say in it, and where that source is managed (issues
//! #1367, #1369, #1471): a base on its own page, an access policy in the Policies block in the Details tab of the role that has it attached.
//! The words are the same for both kinds.

use super::base::Source;
use super::joined::Inherited;
use super::level::{level_label, Level};
use super::open_tab::{self, TabHandle};
use super::plain::join;
use crate::app::state::AppState;
use crate::features::access;
use crate::i18n::{isolate, t};
use crate::router::Route;
use dioxus::prelude::*;

/// Where the source of a cell is managed.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Managed {
    /// The Details tab of the role that is open.
    DetailsHere,
    /// The role page `id`; `details` says it starts on the Details tab (a policy), else on Permissions (a base).
    Role { id: String, details: bool },
}

/// Where the `source` of a cell of the role `current` is managed. A reader may go there too: it changes nothing.
pub(super) fn place_of(source: &Source, current: &str) -> Managed {
    if source.policy && source.holder == current {
        return Managed::DetailsHere;
    }
    Managed::Role {
        id: source.holder.clone(),
        details: source.policy,
    }
}

/// Open `place`. `tab` is the tab of the role page that is open.
pub(super) fn open(st: AppState, tab: Option<TabHandle>, place: &Managed) {
    match place {
        Managed::DetailsHere => {
            if let Some(TabHandle(mut tab)) = tab {
                tab.set(open_tab::DETAILS.to_string());
            }
        }
        Managed::Role { id, details } => {
            if *details {
                open_tab::ask(open_tab::DETAILS);
            }
            st.navigate(Route::Access(access::Route::Roles(Some(id.clone()))));
        }
    }
}

/// The names of the sources in one phrase.
fn names(from: &Inherited) -> String {
    let names: Vec<String> = from.sources.iter().map(|s| isolate(&s.name)).collect();
    join(&names, false)
}

/// "from Author", or "also from Author" when the sources add to what the role allows itself.
pub(super) fn note(from: &Inherited) -> String {
    if from.adds {
        t!("access-cell-also-from-base", base = names(from))
    } else {
        t!("access-cell-from-base", base = names(from))
    }
}

/// The sentence that says where pressing the cell leads.
pub(super) fn opens(source: &Source) -> String {
    if source.policy {
        t!(
            "access-cell-from-policy-open",
            holder = isolate(&source.holder_name)
        )
    } else {
        t!("access-cell-from-base-open", base = isolate(&source.name))
    }
}

/// The words of the menu item that leads to where the source is managed.
pub(super) fn offer(source: &Source) -> String {
    if source.policy {
        t!(
            "access-cell-open-policies",
            holder = isolate(&source.holder_name)
        )
    } else {
        t!("access-cell-open-base", base = isolate(&source.name))
    }
}

/// The sentence that says why the sources, and not the own level of the role, decide the cell. Empty without a grant of its own.
pub(super) fn why(from: &Inherited) -> String {
    let (role, base, level) = (from.role_name.clone(), names(from), level_label(from.own));
    match (from.own, from.level) {
        (Level::No, _) => String::new(),
        (_, Level::Blocked) => {
            t!(
                "access-cell-own-denied",
                role = isolate(&role),
                level = level,
                base = base
            )
        }
        _ if from.fills => {
            t!(
                "access-cell-own-fills",
                role = isolate(&role),
                level = level,
                base = base,
                count = from.sources.len()
            )
        }
        _ => {
            t!(
                "access-cell-own-wider",
                role = isolate(&role),
                level = level,
                base = base,
                count = from.sources.len()
            )
        }
    }
}

/// The tooltip of a cell called `name`: the name, why the sources decide the cell, and where a press `leads`, if anywhere.
pub(super) fn tip(name: &str, from: &Inherited, leads: &str) -> String {
    let why = why(from);
    let said: Vec<&str> = [why.as_str(), leads]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();
    if said.is_empty() {
        name.to_string()
    } else {
        format!("{name}. {}", said.join(" "))
    }
}

#[cfg(test)]
#[path = "source_tests.rs"]
pub(super) mod tests;
