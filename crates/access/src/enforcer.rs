//! Build the casbin enforcer from a schema snapshot: grants become policies,
//! memberships become role links, every role is linked to the roles it is based
//! on (issue #1128) and to the access policies its members hold (issue #1327), every user belongs to `authenticated`, and every other role holds the public role's read grants (issues #576, #744).

use casbin::prelude::*;
use headla_core::*;
use std::ops::Deref;

const MODEL: &str = include_str!("model.conf");

/// The permission engine could not be built.
#[derive(Debug, thiserror::Error)]
#[error("permission engine: {0}")]
pub struct AccessError(#[from] casbin::Error);

impl From<AccessError> for ApiError {
    fn from(e: AccessError) -> Self {
        ApiError::internal(e.to_string())
    }
}

pub(crate) fn role_subject(role: &str) -> String {
    format!("role:{role}")
}

pub(crate) fn user_subject(user: &str) -> String {
    format!("user:{user}")
}

/// The subject that holds a copy of the public role's read grants, which every other role is linked to (issue #744).
const PUBLIC_READS: &str = "public-reads";

/// The schema snapshot plus a casbin enforcer built from its grants.
pub struct Access {
    pub snap: Snapshot,
    pub(crate) enforcer: Enforcer,
}

impl std::fmt::Debug for Access {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Access").finish_non_exhaustive()
    }
}

impl Deref for Access {
    type Target = Snapshot;
    fn deref(&self) -> &Snapshot {
        &self.snap
    }
}

fn line(subject: String, g: &Grant) -> Vec<String> {
    vec![
        subject,
        g.collection.clone(),
        g.privilege.clone(),
        g.effect.clone(),
    ]
}

/// `p` lines: superusers may do anything, one line per grant, and the public read grants once more for `PUBLIC_READS`.
fn policies(snap: &Snapshot) -> Vec<Vec<String>> {
    let mut out = vec![vec![
        "superuser".to_string(),
        "*".into(),
        "*".into(),
        "allow".into(),
    ]];
    let applying = || snap.grants.iter().filter(|g| g.applies());
    out.extend(applying().map(|g| line(role_subject(&g.role_id), g)));
    out.extend(
        applying()
            .filter(|g| g.is_shared_read())
            .map(|g| line(PUBLIC_READS.to_string(), g)),
    );
    out
}

/// `g` lines that give every role but the public one and the superuser roles the public role's read grants, so a signed-in
/// person (through their roles or `authenticated`) and an API token (through its role) may read at least what the public may
/// read; its other grants stay with the public. The public role holds no deny that applies, so only its allows come along; a
/// deny of the caller's own role still wins. A superuser role may do everything already.
fn public_links(snap: &Snapshot) -> Vec<Vec<String>> {
    let mut roles: Vec<&str> = snap
        .roles
        .iter()
        .filter(|r| !r.is_superuser)
        .map(|r| r.id.as_str())
        .collect();
    roles.push(AUTHENTICATED_ROLE);
    roles.sort();
    roles.dedup();
    roles
        .into_iter()
        .filter(|r| *r != ANON_ROLE)
        .map(|r| vec![role_subject(r), PUBLIC_READS.to_string()])
        .collect()
}

/// `g` lines that link every role to each role it is based on, near and far, and to each access policy attached to it or to one of
/// these, so its members hold their grants too; a deny of any of them wins. Only `Snapshot::held` says what that is: a loop ends there,
/// and an administrator role and the built-in roles hold nothing more.
fn held_links(snap: &Snapshot) -> impl Iterator<Item = Vec<String>> + '_ {
    snap.roles.iter().flat_map(|r| {
        let held = snap.held(std::slice::from_ref(&r.id)).into_iter();
        held.map(|id| vec![role_subject(&r.id), role_subject(&id)])
    })
}

/// `g` lines: superuser roles, the bases and the access policies of every role, user memberships, `authenticated` for every user, and the public grants for every role.
fn groups(snap: &Snapshot) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = snap
        .roles
        .iter()
        .filter(|r| r.is_superuser)
        .map(|r| vec![role_subject(&r.id), "superuser".to_string()])
        .collect();
    out.extend(held_links(snap));
    let mut users: Vec<&str> = vec![];
    for ur in &snap.user_roles {
        out.push(vec![user_subject(&ur.user_id), role_subject(&ur.role_id)]);
        users.push(&ur.user_id);
    }
    users.sort();
    users.dedup();
    out.extend(
        users
            .into_iter()
            .map(|u| vec![user_subject(u), role_subject(AUTHENTICATED_ROLE)]),
    );
    out.extend(public_links(snap));
    out
}

impl Access {
    pub async fn build(snap: Snapshot) -> std::result::Result<Access, AccessError> {
        let model = DefaultModel::from_str(MODEL).await?;
        let mut enforcer = Enforcer::new(model, MemoryAdapter::default()).await?;
        enforcer.add_policies(policies(&snap)).await?;
        enforcer.add_grouping_policies(groups(&snap)).await?;
        Ok(Access { snap, enforcer })
    }
}
