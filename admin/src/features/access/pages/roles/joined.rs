//! What a role, its base chain and their access policies give together (issues #1367, #1369, #1471), joined as the server does it: a deny
//! anywhere refuses; else the allows add up, fields and rules each apart from the other, and what is filled in is joined too. Pure logic, so it is unit-tested.
//! The page reads it for a cell of the Access table (`inherited`) and for the plain words above the table (`access_of`).

use super::base::{sources_of, Source};
use super::level::{level_of, policies_of, Level};
use headla_wire::access::{AccessPolicy, Grant, Policy, Role};
use serde_json::{json, Map, Value};

/// A cell in which a base or an access policy has a say: the level that counts and the sources it comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Inherited {
    pub level: Level,
    /// The sources that say it, the nearest first; never empty.
    pub sources: Vec<Source>,
    /// The role allows some itself and the sources add to it.
    pub adds: bool,
    /// The sources give no more items or fields than the role has itself. When nothing is blocked, all they change is what is filled in.
    pub fills: bool,
    /// The level the role itself is set to; No: it has no grant of its own here.
    pub own: Level,
    /// The name of the role the cell belongs to, for the tooltip.
    pub role_name: String,
}

impl Inherited {
    /// The ids of the sources, as the page marks the cell with them.
    pub fn ids(&self) -> String {
        let ids: Vec<&str> = self.sources.iter().map(|s| s.id.as_str()).collect();
        ids.join(" ")
    }
}

/// What one role, or several joined, say about one cell: the grant and its row policies.
type Say = (Grant, Vec<Policy>);

/// What `role` itself says about the cell (`resource`, `privilege`): none when it has no grant there.
fn own_say(
    (grants, policies): (&[Grant], &[Policy]),
    role: &str,
    (resource, privilege): (&str, &str),
) -> Option<Say> {
    let grant = grants
        .iter()
        .find(|g| g.role == role && g.collection == resource && g.privilege == privilege)?;
    let rules = policies_of(policies, role, resource, privilege);
    Some((grant.clone(), rules.into_iter().cloned().collect()))
}

/// Any of the `limits` is enough: none when one of them is no limit, one alone as it is, several as "or".
fn any_of(limits: Vec<Option<Value>>) -> Option<Value> {
    let mut each: Vec<Value> = vec![];
    for limit in limits {
        let limit = limit?;
        if !each.contains(&limit) {
            each.push(limit);
        }
    }
    match each.len() {
        0 | 1 => each.pop(),
        _ => Some(json!({ "_or": each })),
    }
}

/// The rules of several says as one: which items, and what may be saved. A say without a rule reaches every item. An edit without a rule
/// for what is saved uses the one for its items.
fn rules_of(says: &[&Say]) -> (Option<Value>, Option<Value>) {
    let set = |v: &Option<Value>| v.clone().filter(|v| !v.is_null());
    let (mut using, mut check) = (vec![], vec![]);
    for (grant, rules) in says {
        if rules.is_empty() {
            return (None, None);
        }
        for rule in rules {
            let items = set(&rule.using);
            let edit = grant.privilege == "update";
            check.push(set(&rule.check).or(items.clone().filter(|_| edit)));
            using.push(items);
        }
    }
    let (using, check) = (any_of(using), any_of(check));
    let check = check.filter(|c| using.as_ref() != Some(c));
    (using, check)
}

/// The fields of several says: all of them (none) when one has no list, else every field once.
fn columns_of(says: &[&Say]) -> Option<Vec<String>> {
    let mut all = vec![];
    for (grant, _) in says {
        all.extend(grant.columns.as_ref()?.iter().cloned());
    }
    all.sort();
    all.dedup();
    Some(all)
}

/// What several says fill in: for a field that two of them fill, the grant with the lowest id decides.
fn presets_of(says: &[&Say]) -> Option<Map<String, Value>> {
    let mut grants: Vec<&Grant> = says.iter().map(|(grant, _)| grant).collect();
    grants.sort_by_key(|g| std::cmp::Reverse(g.id));
    let filled: Map<String, Value> = grants
        .into_iter()
        .filter_map(|g| g.presets.clone())
        .flatten()
        .collect();
    (!filled.is_empty()).then_some(filled)
}

/// Several says as the server joins them; none when nobody says anything. A single one is left as it is.
fn join(says: &[&Say]) -> Option<Say> {
    let (first, _) = says.first()?;
    if let Some((deny, _)) = says.iter().find(|(g, _)| g.effect == "deny") {
        return Some((deny.clone(), vec![]));
    }
    if let [one] = says {
        return Some((*one).clone());
    }
    let (using, check) = rules_of(says);
    let rule = Policy {
        role: first.role.clone(),
        collection: first.collection.clone(),
        privilege: first.privilege.clone(),
        using,
        check,
        ..Policy::default()
    };
    let limits = rule.using.is_some() || rule.check.is_some();
    let grant = Grant {
        columns: columns_of(says),
        presets: presets_of(says),
        ..first.clone()
    };
    Some((grant, if limits { vec![rule] } else { vec![] }))
}

/// Do two groups of says come to the same?
fn same(a: &[&Say], b: &[&Say]) -> bool {
    let sum = |says: &[&Say]| {
        let deny = says.iter().any(|(g, _)| g.effect == "deny");
        let limits = || (columns_of(says), presets_of(says), rules_of(says));
        (says.is_empty(), deny, (!deny).then(limits))
    };
    sum(a) == sum(b)
}

/// The sources (`says`, the nearest first) whose say makes the result of the cell, given what the role says itself: the nearest one that is
/// enough alone, else every one that adds something to those before it.
fn deciding<'a>(own: &[&'a Say], says: &[(&'a Source, &'a Say)]) -> Vec<&'a Source> {
    let all: Vec<&Say> = own
        .iter()
        .copied()
        .chain(says.iter().map(|s| s.1))
        .collect();
    let with = |held: &[&'a Say], say: &'a Say| [held, &[say]].concat();
    if let Some((source, _)) = says.iter().find(|(_, say)| same(&with(own, say), &all)) {
        return vec![source];
    }
    let mut held = own.to_vec();
    let mut out = vec![];
    for (source, say) in says {
        let more = with(&held, say);
        if !same(&more, &held) {
            out.push(*source);
            held = more;
        }
    }
    out
}

/// What the bases of `role` and the access policies attached to it or to a base have to say in the cell (`resource`, `privilege`): none
/// when the answer is the role's own, a deny of the role included. A deny of a source shows although the role allows, and so does a source
/// that allows more than the role itself.
pub fn inherited(
    roles: &[Role],
    grants: &[Grant],
    policies: &[Policy],
    named: &[AccessPolicy],
    role: &str,
    (resource, privilege): (&str, &str),
) -> Option<Inherited> {
    let (data, cell) = ((grants, policies), (resource, privilege));
    let own = own_say(data, role, cell);
    let reach = sources_of(role, roles, named);
    let found: Vec<(&Source, Say)> = reach
        .iter()
        .filter_map(|source| Some((source, own_say(data, &source.id, cell)?)))
        .collect();
    let own: Vec<&Say> = own.iter().collect();
    let says: Vec<(&Source, &Say)> = found.iter().map(|(source, say)| (*source, say)).collect();
    let all: Vec<&Say> = own
        .iter()
        .copied()
        .chain(says.iter().map(|s| s.1))
        .collect();
    if same(&own, &all) {
        return None;
    }
    let level = |(grant, rules): Say| {
        let holder = grant.role.clone();
        level_of(&[grant], &rules, &holder, resource, privilege)
    };
    // Something differs from the role alone (see above): with the same fields and rules, it is what is filled in, or a deny.
    let fills = (columns_of(&own), rules_of(&own)) == (columns_of(&all), rules_of(&all));
    let (shown, set) = (level(join(&all)?), join(&own).map(level));
    Some(Inherited {
        level: shown,
        sources: deciding(&own, &says).into_iter().cloned().collect(),
        adds: set == Some(shown),
        fills,
        own: set.unwrap_or(Level::No),
        role_name: roles.iter().find(|r| r.id == role)?.name.clone(),
    })
}

/// The names of the bases and access policies of `role` that set a level of their own anywhere, the nearest first: "In plain words" says
/// that they count.
pub fn sources_that_count(
    roles: &[Role],
    named: &[AccessPolicy],
    grants: &[Grant],
    role: &str,
) -> Vec<String> {
    sources_of(role, roles, named)
        .into_iter()
        .filter(|source| grants.iter().any(|g| g.role == source.id))
        .map(|source| source.name)
        .collect()
}

/// Everything `role` may do, its bases and access policies counted, written as grants and row policies of the role itself.
pub fn access_of(
    roles: &[Role],
    (grants, policies): (&[Grant], &[Policy]),
    role: &str,
) -> (Vec<Grant>, Vec<Policy>) {
    let reach = sources_of(role, roles, &[]);
    let holders: Vec<&str> = std::iter::once(role)
        .chain(reach.iter().map(|s| s.id.as_str()))
        .collect();
    let mut cells: Vec<(&str, &str)> = grants
        .iter()
        .filter(|g| holders.contains(&g.role.as_str()))
        .map(|g| (g.collection.as_str(), g.privilege.as_str()))
        .collect();
    cells.sort_unstable();
    cells.dedup();
    let (mut held, mut rules) = (vec![], vec![]);
    for cell in cells {
        let says: Vec<Say> = holders
            .iter()
            .filter_map(|holder| own_say((grants, policies), holder, cell))
            .collect();
        let Some((mut grant, limits)) = join(&says.iter().collect::<Vec<_>>()) else {
            continue;
        };
        grant.role = role.to_string();
        held.push(grant);
        rules.extend(limits.into_iter().map(|mut rule| {
            rule.role = role.to_string();
            rule
        }));
    }
    (held, rules)
}

#[cfg(test)]
#[path = "base_policy_tests.rs"]
mod policy_tests;
#[cfg(test)]
#[path = "joined_tests.rs"]
mod tests;
