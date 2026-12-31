//! A checked change to the grant for (role or access policy, collection, privilege).

use super::{holder_id, presets};
use headla_core::items::told;
use headla_core::*;
use serde_json::{Map, Value};

/// The grant a caller asks for, not checked yet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GrantRequest<'a> {
    /// The role (its id or key) or access policy (its id) that holds the grant.
    pub role: &'a str,
    pub collection: &'a str,
    pub privilege: &'a str,
    /// None removes the grant.
    pub effect: Option<&'a str>,
    /// None = all columns.
    pub columns: Option<Vec<String>>,
    /// The presets (issue #1310). None: not mentioned, so an allow grant that is replaced by one keeps its own; `Some(None)` or an
    /// empty object clears them.
    pub presets: Option<Option<Map<String, Value>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrantChange {
    /// The id of the role or access policy that holds the grant.
    pub role: String,
    pub collection: String,
    pub privilege: &'static str,
    /// None removes the grant.
    pub effect: Option<&'static str>,
    /// None = all columns. Always None for a deny.
    pub columns: Option<Vec<String>>,
    /// The checked presets the request gives (`Some(None)`: none). None: not mentioned, so an allow that replaces an allow keeps those
    /// that are stored when it is saved (issue #1411). Never any for a deny.
    pub presets: Option<Option<Map<String, Value>>>,
}

fn effect_of(effect: Option<&str>) -> ApiResult<Option<&'static str>> {
    match effect {
        None => Ok(None),
        Some("allow") => Ok(Some("allow")),
        Some("deny") => Ok(Some("deny")),
        Some(_) => Err(ApiError::invalid_payload("Effect must be allow or deny.")),
    }
}

/// A column list names fields the target has: those of the collection `c`, else those the system area `coll` declares for `privilege`.
/// An area that declares none enforces no list, so any list is refused (issues #1095 and #1140).
fn check_columns(
    c: Option<&Collection>,
    (coll, privilege): (&str, &str),
    columns: &Option<Vec<String>>,
) -> ApiResult<()> {
    let Some(cols) = columns else {
        return Ok(());
    };
    let area = resources::find(coll);
    let declared = area.map_or(&[][..], |r| r.columns_for(privilege));
    if c.is_none() && declared.is_empty() {
        let message = if area.is_some_and(|r| !r.columns.is_empty()) {
            format!("\"{coll}\" has no field rules for \"{privilege}\", so a grant of it can't have a column list.", coll = told(coll))
        } else {
            format!(
                "\"{coll}\" has no field rules, so a grant on it can't have a column list.",
                coll = told(coll)
            )
        };
        return Err(ApiError::invalid_payload(message));
    }
    let known = |col: &str| match c {
        Some(c) => c.field(col).is_some(),
        None => declared.contains(&col),
    };
    match cols.iter().find(|col| !known(col)) {
        Some(col) => Err(ApiError::invalid_payload(format!(
            "Field \"{col}\" doesn't exist in \"{coll}\".",
            col = told(col),
            coll = told(coll)
        ))),
        None => Ok(()),
    }
}

impl GrantChange {
    /// The change `asked` for, or why it is refused. `now` is the time in seconds since 1970, which a preset of `now` is tried with.
    pub fn check(snap: &Snapshot, asked: GrantRequest<'_>, now: i64) -> ApiResult<GrantChange> {
        let GrantRequest {
            role,
            collection: coll,
            privilege,
            effect,
            columns,
            presets,
        } = asked;
        let privilege = check_privilege(privilege)?;
        let role_id = holder_id(snap, role)?;
        let c = snap.collection(coll);
        if c.is_none() && !resources::is_resource(coll) {
            return Err(ApiError::invalid_payload(format!(
                "\"{coll}\" is not a collection or system resource.",
                coll = told(coll)
            )));
        }
        let effect = effect_of(effect)?;
        if role_id == ANON_ROLE && effect == Some("deny") {
            return Err(ApiError::invalid_payload(
                "The public role can't block anything: everyone who signs in holds its grants. Leave out what the public may not do.",
            ));
        }
        check_columns(c, (coll, privilege), &columns)?;
        let on = presets::Target {
            role: &role_id,
            collection: c,
            name: coll,
            privilege,
            allows: effect == Some("allow"),
            now,
        };
        let presets = presets.map(|given| given.filter(|p| !p.is_empty()));
        if let Some(Some(given)) = &presets {
            on.check(given)?;
        }
        Ok(GrantChange {
            presets,
            role: role_id,
            collection: coll.into(),
            privilege,
            effect,
            columns: if effect == Some("deny") {
                None
            } else {
                columns
            },
        })
    }
}

#[cfg(test)]
#[path = "grants_tests.rs"]
mod tests;
