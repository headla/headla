//! The rule of the fake user repository that the last active administrator stays (as the database keeps it).

use super::people::{locked, FakeUsers};
use headla_core::*;

impl FakeUsers {
    /// Active people in a superuser role, with `id` as `change` leaves them (None: removed).
    fn administrators_after(
        &self,
        id: &str,
        change: Option<(&User, Option<&[String]>)>,
    ) -> ApiResult<(usize, usize)> {
        let supers = locked(&self.superuser_roles)?.clone();
        let roles = locked(&self.roles)?.clone();
        let users = locked(&self.users)?.clone();
        let admin = |u: &User, held: &[String]| {
            u.status == "active" && held.iter().any(|r| supers.contains(r))
        };
        let held = |u: &User| roles.get(&u.id).cloned().unwrap_or_default();
        let before = users.iter().filter(|u| admin(u, &held(u))).count();
        let after = users
            .iter()
            .filter_map(|u| match (u.id == id, change) {
                (false, _) => Some((u.clone(), held(u))),
                (true, None) => None,
                (true, Some((new, r))) => Some((
                    new.clone(),
                    r.map(<[String]>::to_vec).unwrap_or_else(|| held(u)),
                )),
            })
            .filter(|(u, r)| admin(u, r))
            .count();
        Ok((before, after))
    }

    /// As the database does: a change that leaves no active administrator is refused.
    pub(super) fn keep_an_administrator(
        &self,
        id: &str,
        change: Option<(&User, Option<&[String]>)>,
    ) -> ApiResult<()> {
        match self.administrators_after(id, change)? {
            (before, 0) if before > 0 => Err(last_administrator()),
            _ => Ok(()),
        }
    }
}
