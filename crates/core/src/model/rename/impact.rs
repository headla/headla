//! What a rename touches, in words (shown before a person confirms it), and which row policies it rewrites.

use super::{apply, Change};
use crate::access::RowPolicy;
use crate::model::{relations, AliasKind, Snapshot};
use serde::Serialize;

/// What a person is shown before confirming: what the change touches, in words.
#[derive(Debug, Default, Clone, PartialEq, Serialize)]
pub struct Impact {
    /// Relations and the fields that read from the renamed one: `posts.author points at authors`.
    pub relations: Vec<String>,
    /// Roles and access policies with a grant on the collection: `editor: select, update`.
    pub grants: Vec<String>,
    /// Grants that list the field as a column.
    pub column_grants: Vec<String>,
    /// Row policies on the collection, or whose condition names the field.
    pub row_policies: Vec<String>,
    /// The rest: the title field, the old key that keeps working, and what clients have to change.
    pub other: Vec<String>,
}

/// The row policies whose conditions the change rewrites.
pub fn policies_changed(before: &Snapshot, after: &Snapshot) -> Vec<RowPolicy> {
    after
        .row_policies
        .iter()
        .filter(|p| {
            before
                .row_policies
                .iter()
                .find(|b| b.id == p.id)
                .is_some_and(|b| b.using_expr != p.using_expr || b.check_expr != p.check_expr)
        })
        .cloned()
        .collect()
}

/// What the change touches.
pub fn impact(snap: &Snapshot, change: &Change) -> Impact {
    let after = apply(snap, change, None, 0);
    let mut out = Impact {
        row_policies: policies_changed(snap, &after)
            .iter()
            .map(|p| policy_line(snap, p))
            .collect(),
        ..Impact::default()
    };
    match change {
        Change::Collection { old, .. } => {
            collection_impact(snap, old, &mut out);
            out.other.push(format!("Clients that call /items/{old} have to use the new key (or the old key while it still works)."));
        }
        Change::Field {
            collection, old, ..
        } => {
            field_impact(snap, (collection, old), &mut out);
            out.other.push(format!("Clients that send, read, filter or sort by \"{old}\" have to use the new key (or the old key while it still works)."));
        }
    }
    out
}

/// The role or access policy of a grant in a sentence: its name (the people who manage roles know it by that), or its id when it is gone
/// (issue #282).
fn holder_name(snap: &Snapshot, id: &str) -> String {
    snap.holder(id)
        .map_or_else(|| id.to_string(), |h| h.name.to_string())
}

fn policy_line(snap: &Snapshot, p: &RowPolicy) -> String {
    format!(
        "{}: \"{}\" on {} ({})",
        holder_name(snap, &p.role_id),
        p.name,
        p.collection,
        p.privilege
    )
}

/// A relation field in words: `posts.author points at authors`, or what a field with no column reads.
fn relation_line(collection: &str, f: &crate::model::Field) -> Option<String> {
    let related = f.related_collection.as_deref()?;
    relations::of(f)?;
    Some(format!("{collection}.{} points at {related}", f.field))
}

fn collection_impact(snap: &Snapshot, old: &str, out: &mut Impact) {
    for c in &snap.collections {
        for f in c.fields.iter().filter(|f| {
            c.collection == old
                || f.related_collection.as_deref() == Some(old)
                || f.junction_collection.as_deref() == Some(old)
        }) {
            out.relations.extend(relation_line(&c.collection, f));
        }
    }
    let mut roles: Vec<(&str, Vec<&str>)> = vec![];
    for g in snap.grants.iter().filter(|g| g.collection == old) {
        match roles.iter_mut().find(|(r, _)| *r == g.role_id) {
            Some((_, list)) => list.push(&g.privilege),
            None => roles.push((&g.role_id, vec![&g.privilege])),
        }
    }
    out.grants = roles
        .into_iter()
        .map(|(r, list)| format!("{}: {}", holder_name(snap, r), list.join(", ")))
        .collect();
    out.row_policies.extend(
        snap.row_policies
            .iter()
            .filter(|p| p.collection == old)
            .map(|p| policy_line(snap, p)),
    );
    out.other.extend(
        snap.aliases
            .iter()
            .filter(|a| a.kind == AliasKind::Field && a.collection == old)
            .map(|a| {
                format!(
                    "The old key \"{}\" of the field \"{}\" moves with it.",
                    a.old_key, a.new_key
                )
            }),
    );
}

fn field_impact(snap: &Snapshot, (coll, old): (&str, &str), out: &mut Impact) {
    for c in &snap.collections {
        for f in &c.fields {
            let own = c.collection == coll && f.field == old;
            let reads = f.related_field.as_deref() == Some(old)
                && (f
                    .junction_collection
                    .as_deref()
                    .or(f.related_collection.as_deref())
                    == Some(coll));
            let via = f.junction_field.as_deref() == Some(old)
                && f.junction_collection.as_deref() == Some(coll);
            if own || reads || via {
                out.relations
                    .extend(relation_line(&c.collection, f).map(|l| {
                        if own {
                            l
                        } else {
                            format!("{l}, through {coll}.{old}")
                        }
                    }));
            }
        }
    }
    for g in snap.grants.iter().filter(|g| {
        g.collection == coll
            && g.columns
                .as_ref()
                .is_some_and(|c| c.iter().any(|k| k == old))
    }) {
        out.column_grants.push(format!(
            "{}: {} lists the column",
            holder_name(snap, &g.role_id),
            g.privilege
        ));
    }
    for g in snap
        .grants
        .iter()
        .filter(|g| g.collection == coll && g.presets.as_ref().is_some_and(|p| p.contains_key(old)))
    {
        let role = holder_name(snap, &g.role_id);
        out.column_grants
            .push(format!("{role}: {} fills the field in", g.privilege));
    }
    if snap
        .collection(coll)
        .is_some_and(|c| c.title_field.as_deref() == Some(old))
    {
        out.other.push(format!(
            "{coll} shows this field as the title of its items."
        ));
    }
}
