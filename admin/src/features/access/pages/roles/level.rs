//! What a cell of the Access table says (issue #106): No, All, Some or Blocked, worked out from the grants and row policies of the
//! role, and what the side panel of a Some cell turns into when it is saved: one grant (with its fields) and one row policy (which
//! items, and what may be saved). Pure logic, so it is unit-tested.

use super::preset::{self, Preset};
pub use super::refusal::{Refusal, Step};
use crate::i18n::t;
use headla_core::ANON_ROLE;
use headla_wire::access::{Grant, GrantBody, Policy, PolicyBody};
use serde_json::Value;

pub use super::scope::{
    asks_fields, asks_items, asks_save, filter_of, scope_kind, scope_of, with_kind, Scope,
};

/// The four privileges of a row, in table order: See, Add, Edit, Delete.
pub const PRIVILEGES: [&str; 4] = ["select", "insert", "update", "delete"];

/// How much of a collection a role may use for one privilege.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    No,
    All,
    Some,
    Blocked,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::No, Level::All, Level::Some, Level::Blocked];

    pub fn key(self) -> &'static str {
        match self {
            Level::No => "no",
            Level::All => "all",
            Level::Some => "some",
            Level::Blocked => "blocked",
        }
    }
}

/// What a person may choose in a cell. A cell whose grant nothing can limit (`area::can_limit`) has no Some. The public role has no
/// Blocked: everyone who signs in holds its grants, so a deny there would shut them all out (issue #576).
pub fn choices(limits: bool, role: &str) -> Vec<Level> {
    Level::ALL
        .into_iter()
        .filter(|l| limits || *l != Level::Some)
        .filter(|l| role != ANON_ROLE || *l != Level::Blocked)
        .collect()
}

/// A deny stored on the public role before issue #576: the server no longer applies it, so the cell says so.
pub fn no_longer_applies(level: Level, role: &str) -> bool {
    level == Level::Blocked && role == ANON_ROLE
}

/// The level a cell shows: an old deny on the public role changes nothing, so it is shown as No (issue #572).
pub fn shown(level: Level, role: &str) -> Level {
    if no_longer_applies(level, role) {
        Level::No
    } else {
        level
    }
}

/// The policies of one cell.
pub fn policies_of<'a>(
    policies: &'a [Policy],
    role: &str,
    resource: &str,
    privilege: &str,
) -> Vec<&'a Policy> {
    policies
        .iter()
        .filter(|p| p.role == role && p.collection == resource && p.privilege == privilege)
        .collect()
}

/// A limit is a filter that says something.
fn limits(expr: &Option<Value>) -> bool {
    expr.as_ref().is_some_and(|v| !v.is_null())
}

/// The level of one cell: a deny is Blocked; an allow with fields, or with a row policy that limits, is Some; any other allow is All.
pub fn level_of(
    grants: &[Grant],
    policies: &[Policy],
    role: &str,
    resource: &str,
    privilege: &str,
) -> Level {
    let grant = grants
        .iter()
        .find(|g| g.role == role && g.collection == resource && g.privilege == privilege);
    match grant.map(|g| (g.effect.as_str(), &g.columns, g.presets.is_some())) {
        None => Level::No,
        Some(("deny", ..)) => Level::Blocked,
        Some((_, columns, filled)) => {
            let limited = policies_of(policies, role, resource, privilege)
                .iter()
                .any(|p| limits(&p.using) || limits(&p.check));
            if columns.is_some() || filled || limited {
                Level::Some
            } else {
                Level::All
            }
        }
    }
}

/// The words for a privilege in the Access table: See, Add, Edit, Delete.
pub fn action_label(privilege: &str) -> String {
    match privilege {
        "select" => t!("access-action-select"),
        "insert" => t!("access-action-insert"),
        "update" => t!("access-action-update"),
        _ => t!("access-action-delete"),
    }
}

/// The words for a level.
pub fn level_label(level: Level) -> String {
    match level {
        Level::No => t!("access-level-no"),
        Level::All => t!("access-level-all"),
        Level::Some => t!("access-level-some"),
        Level::Blocked => t!("access-level-blocked"),
    }
}

/// What the side panel of a cell holds while it is open.
#[derive(Clone, PartialEq, Debug)]
pub struct CellDraft {
    pub collection: String,
    pub privilege: String,
    pub items: Scope,
    /// The fields they may use; none: all of them.
    pub fields: Option<Vec<String>>,
    pub save: Scope,
    /// What the server fills in when a write leaves a field out (an add or an edit); see `preset`.
    pub presets: Vec<Preset>,
    /// The row policy this draft changes, if the cell has one, and its name.
    pub policy: Option<i64>,
    pub name: String,
    /// Why the last Done was refused, shown in the panel; empty: it was not. It goes with the draft, so no other cell shows it.
    pub error: Refusal,
}

impl CellDraft {
    /// Whether both drafts answer the questions of the panel alike. The policy, its name and the error are not answers of the person.
    pub fn same_choices(&self, other: &CellDraft) -> bool {
        (&self.items, &self.fields, &self.save, &self.presets)
            == (&other.items, &other.fields, &other.save, &other.presets)
    }

    /// The field of the "Fill in" row that shows the refusal. None for a refusal with its own title, which also says what was saved
    /// before it: the panel shows that one whole.
    pub fn refused_row(&self) -> Option<&str> {
        let Refusal { title, text, step } = &self.error;
        preset::refused(text, &self.presets, &self.fields)
            .filter(|_| title.is_empty() && *step == Some(Step::Grant))
    }
}

/// The draft that shows what the cell says now.
pub fn draft_of(
    grants: &[Grant],
    policies: &[Policy],
    role: &str,
    resource: &str,
    privilege: &str,
) -> CellDraft {
    let policy = policies_of(policies, role, resource, privilege)
        .into_iter()
        .next();
    let grant = grants
        .iter()
        .find(|g| g.role == role && g.collection == resource && g.privilege == privilege);
    let columns = grant.and_then(|g| g.columns.clone());
    CellDraft {
        collection: resource.to_string(),
        privilege: privilege.to_string(),
        items: scope_of(&policy.and_then(|p| p.using.clone())),
        fields: columns,
        save: scope_of(&policy.and_then(|p| p.check.clone())),
        presets: preset::from_map(grant.and_then(|g| g.presets.as_ref())),
        policy: policy.map(|p| p.id),
        name: policy.map(|p| p.name.clone()).unwrap_or_default(),
        error: Refusal::default(),
    }
}

/// What to do with the row policy of a cell.
#[derive(Clone, PartialEq, Debug)]
pub enum PolicyChange {
    Keep,
    Create(PolicyBody),
    Update(i64, PolicyBody),
    Remove(i64),
}

/// What saving a draft changes: the allow grant and the row policy.
#[derive(Clone, PartialEq, Debug)]
pub struct Plan {
    pub grant: GrantBody,
    pub policy: PolicyChange,
}

/// Work out what saving the draft does; what is wrong with it is the message to show.
pub fn plan(role: &str, d: &CellDraft) -> Result<Plan, String> {
    let p = d.privilege.as_str();
    if asks_fields(p) && d.fields.as_ref().is_some_and(Vec::is_empty) {
        return Err(t!("access-panel-choose-a-field"));
    }
    let using = if asks_items(p) {
        filter_of(&d.items, "USING")?
    } else {
        Value::Null
    };
    let check = if asks_save(p) {
        filter_of(&d.save, "CHECK")?
    } else {
        Value::Null
    };
    if preset::asks_fill_in(p, &d.collection) {
        if let Some(said) = preset::open(&d.presets).map(|(field, why)| why.said(field)) {
            return Err(said);
        }
    }
    let grant = GrantBody {
        role: role.into(),
        collection: d.collection.clone(),
        privilege: p.into(),
        effect: "allow".into(),
        columns: d.fields.clone().filter(|_| asks_fields(p)),
        // An add and an edit send what is filled in, none clears it; the other privileges leave it out.
        presets: preset::asks_fill_in(p, &d.collection).then(|| preset::to_map(&d.presets)),
    };
    let policy = match (using.is_null() && check.is_null(), d.policy) {
        (true, Some(id)) => PolicyChange::Remove(id),
        (true, None) => PolicyChange::Keep,
        (false, id) => {
            let body = PolicyBody {
                role: role.into(),
                collection: d.collection.clone(),
                privilege: p.into(),
                name: Some(d.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("{p}-limits")),
                using,
                check,
            };
            id.map_or(PolicyChange::Create(body.clone()), |i| {
                PolicyChange::Update(i, body)
            })
        }
    };
    Ok(Plan { grant, policy })
}

#[cfg(test)]
#[path = "level_tests.rs"]
mod tests;
