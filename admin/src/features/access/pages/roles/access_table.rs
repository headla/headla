//! The Access table (issue #106): collections down the side, See / Add / Edit / Delete across, each cell No, All, Some or Blocked, and
//! nothing else: five columns. Some opens the side panel. Below 760 px each collection is a card with the four actions in a 2x2 grid,
//! each labelled, so nothing scrolls sideways. The rows are in sections under the headings of the navigation (issue #360).

use super::area::can_limit;
use super::cell::{LevelCell, Place};
use super::joined::inherited;
use super::level::{action_label, CellDraft, PRIVILEGES};
use super::matrix_cell::row_title;
use super::panel::AccessPanel;
use super::sections::{sections, Section};
use crate::app::state::AppState;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_wire::access::{AccessPolicy, Grant, Policy, Role};

/// The id and the title of every collection, in the order of the data model.
fn collections_of(st: AppState) -> Vec<(String, String)> {
    let schema = st.schema.read().clone().unwrap_or_default();
    schema
        .collections
        .iter()
        .map(|c| (c.name.clone(), row_title(&c.name, "")))
        .collect()
}

/// The sections of the table: the collections, the files, then the areas under the headings of their groups.
pub fn sections_of(st: AppState) -> Vec<Section> {
    sections(&collections_of(st))
}

/// The rows' names and ids, in the order the table shows them.
pub fn resources_of(st: AppState) -> Vec<(String, String)> {
    sections_of(st).into_iter().flat_map(|s| s.rows).collect()
}

/// The heading of a section, in the language of the person.
fn heading(section: &Section) -> String {
    crate::i18n::text(section.heading, &[])
}

/// The collections that hold a single item (Site settings): they have no Add and no Delete.
fn singles(schema: &crate::app::state::Schema) -> Vec<String> {
    schema
        .collections
        .iter()
        .filter(|c| c.is_single)
        .map(|c| c.name.clone())
        .collect()
}

/// The table of one holder: a role or an access policy. `current` is its id; `who` is how a sentence names it ("Editors", "This policy").
#[component]
pub fn AccessTable(
    roles: Vec<Role>,
    grants: Vec<Grant>,
    policies: Vec<Policy>,
    #[props(default)] access_policies: Vec<AccessPolicy>,
    current: String,
    who: String,
    locked: bool,
) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let panel = use_signal(|| None::<CellDraft>);
    let single = singles(&schema);
    rsx! {
        table { class: if locked { "access-table is-read" } else { "access-table" }, "data-testid": "permissions-table",
            thead { tr {
                th { scope: "col", {t!("access-roles-area")} }
                for p in PRIVILEGES { th { key: "{p}", scope: "col", class: "act", "data-col-kind": "action", {action_label(p)} } }
            } }
            tbody {
                for section in sections_of(st) {
                    Fragment { key: "{section.heading}",
                        tr { class: "group-row", th { scope: "colgroup", colspan: "5", {heading(&section)} } }
                        for (id, title) in section.rows {
                            MatrixRow {
                                key: "{id}", id: id.clone(), title, single: single.contains(&id), grants: grants.clone(),
                                policies: policies.clone(), panel, current: current.clone(), locked, roles: roles.clone(), access_policies: access_policies.clone(),
                            }
                        }
                    }
                }
            }
        }
        // How to pick a level is no help to a person who may only read the role (issue #546).
        if !locked {
            div { class: "dimmed small", style: "padding:0.625rem 1rem", {t!("access-table-help")} }
        }
        if panel().is_some() {
            AccessPanel { draft: panel, role: current, who, schema }
        }
    }
}

/// One row of the table: an area or a collection with its four cells.
#[component]
fn MatrixRow(
    id: String,
    title: String,
    single: bool,
    grants: Vec<Grant>,
    policies: Vec<Policy>,
    panel: Signal<Option<CellDraft>>,
    current: String,
    locked: bool,
    roles: Vec<Role>,
    access_policies: Vec<AccessPolicy>,
) -> Element {
    rsx! {
        tr { "data-testid": "grant-row-{id}",
            th { scope: "row", class: "coll", "{title}" }
            for privilege in PRIVILEGES {
                // A single item (Site settings) is not added and not deleted: those two cells are not there.
                if single && [PRIVILEGES[1], PRIVILEGES[3]].contains(&privilege) {
                    // Muted words say why the cell has no button (issue #342: a bare dash read as the dash of a No).
                    td { key: "{privilege}", class: "cell na", title: t!("access-roles-not-possible"),
                        span { class: "level-na", {t!("access-roles-does-not-apply")} }
                    }
                } else {
                    MatrixCell {
                        key: "{privilege}", place: Place { resource: id.clone(), privilege, role: current.clone() }, title: title.clone(),
                        grants: grants.clone(), policies: policies.clone(), panel, locked, roles: roles.clone(), access_policies: access_policies.clone(),
                    }
                }
            }
        }
    }
}

/// One cell: the level of the role, or what counts when its bases or access policies have a say in it (issues #1369, #1471).
#[component]
fn MatrixCell(
    place: Place,
    title: String,
    grants: Vec<Grant>,
    policies: Vec<Policy>,
    panel: Signal<Option<CellDraft>>,
    locked: bool,
    roles: Vec<Role>,
    access_policies: Vec<AccessPolicy>,
) -> Element {
    let Place {
        resource,
        privilege,
        role,
    } = place.clone();
    let from = inherited(
        &roles,
        &grants,
        &policies,
        &access_policies,
        &role,
        (&resource, privilege),
    );
    let stands = from
        .is_some()
        .then_some("wrap: the source stands under the level, on as many lines as its name takes");
    rsx! {
        td { class: "cell", "data-act": action_label(privilege), "data-layout-ok": stands,
            LevelCell { place, title, limits: can_limit(&resource, privilege), locked, grants, policies, panel, from }
        }
    }
}
