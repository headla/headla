//! What the fake user repository stores for a save of a person, as the database does.

use super::people::{locked, FakeUsers, Held};
use headla_core::{roles_changed_meanwhile, ApiError, ApiResult, User, INVITE_ACCEPTED};
use headla_db::{Basis, Checked, PersonChange, Raise};
use std::sync::Arc;
use tokio::sync::Notify;

/// A change another request makes to a person.
pub type Meanwhile = Box<dyn FnOnce(&mut User) + Send>;

/// As the database does (`hold_as_checked`): refused when the person `id` no longer has the roles of `checked`.
pub(super) fn as_checked(held: &Held, id: &str, checked: &Checked) -> ApiResult<()> {
    let now = locked(held)?.get(id).cloned().unwrap_or_default();
    match checked {
        Checked::Roles(roles) if *roles != now => Err(roles_changed_meanwhile()),
        _ => Ok(()),
    }
}

impl FakeUsers {
    /// The next save stops once it is written: `saved` is notified, and the save returns when `go` is notified, so a test can
    /// run a step between a save and what its caller does after it. Gives (saved, go).
    pub fn pause_after_update(&self) -> (Arc<Notify>, Arc<Notify>) {
        let both = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        if let Ok(mut p) = self.pause.lock() {
            *p = Some(both.clone());
        }
        both
    }

    /// The error of a read by id that a test planned with `fail_get`; the read after it works again.
    pub(super) fn planned_fault(&self) -> ApiResult<()> {
        let mut plan = locked(&self.fail_get)?;
        match plan.take() {
            Some(0) => Err(ApiError::internal("the fake database refused the read")),
            left => {
                *plan = left.map(|n| n - 1);
                Ok(())
            }
        }
    }

    /// The person `id` chose the time zone `zone` in their profile (a person read from the database carries it).
    pub fn choose_zone(&self, id: &str, zone: &str) {
        self.change(id, |u| u.time_zone = Some(zone.to_string()));
    }

    /// Change the stored person `id` directly, as a write the test does not look at.
    pub fn change(&self, id: &str, how: impl FnOnce(&mut User)) {
        if let Ok(mut all) = self.users.lock() {
            all.iter_mut().find(|u| u.id == id).map(how);
        }
    }

    /// Is the person `id` still as `basis` says, once the change of `meanwhile` is made?
    pub(super) fn still(&self, id: &str, basis: Basis<'_>) -> ApiResult<bool> {
        self.meanwhile(id)?;
        let all = locked(&self.users)?;
        let stored = all.iter().find(|u| u.id == id);
        Ok(stored.is_some_and(|u| basis.holds(&u.email, &u.password_hash)))
    }

    /// As the database does (`renew_password_hash`): only the hash changes, and only while it is still `checked`.
    pub(super) fn renew(&self, id: &str, checked: &str, new: &str) -> ApiResult<bool> {
        if self.fail_update.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(ApiError::internal("the renewal failed"));
        }
        let still = self.still(id, Basis::Password(checked))?;
        if still {
            self.change(id, |u| u.password_hash = new.into());
        }
        Ok(still)
    }

    /// Count a failed sign-in of the person `id` (`fail_sign_in`): did it lock the account?
    pub(super) fn failed(&self, id: &str, failures: u32, until: i64, now: i64) -> ApiResult<bool> {
        let mut users = locked(&self.users)?;
        let Some(u) = users.iter_mut().find(|x| x.id == id) else {
            return Ok(false);
        };
        if u.locked_until > now {
            return Ok(false);
        }
        u.failed_sign_ins += 1;
        if u.failed_sign_ins >= i64::from(failures) {
            u.failed_sign_ins = 0;
            u.locked_until = until;
            return Ok(true);
        }
        Ok(false)
    }

    /// As the database does: is the person `id` still invited, once the change of `meanwhile` is made?
    pub(super) fn still_invited(&self, id: &str) -> ApiResult<()> {
        self.meanwhile(id)?;
        match locked(&self.users)?.iter().find(|u| u.id == id) {
            Some(u) if u.status == "invited" => Ok(()),
            Some(_) => Err(ApiError::conflict(INVITE_ACCEPTED)),
            None => Err(ApiError::forbidden()),
        }
    }

    /// Make the change another request makes to the person `id`, if the test set one.
    fn meanwhile(&self, id: &str) -> ApiResult<()> {
        if let Some(other) = locked(&self.meanwhile)?.take() {
            self.change(id, other);
        }
        Ok(())
    }

    /// A new password or a new address ends the open password links of the person.
    pub(super) fn end_links(&self, stored: &User, saved: &User) {
        let new = stored.email != saved.email || stored.password_hash != saved.password_hash;
        if let Some(links) = self.links.as_ref().filter(|_| new) {
            links.end_password_links(&saved.id);
        }
    }
}

/// The person `stored` after the save `c`: the fields it leaves out stay, a new password lifts the lock, and the token version is only
/// ever raised by one.
pub(super) fn after(stored: &User, c: &PersonChange<'_>, raise: Raise<'_>) -> User {
    let or = |new: Option<&str>, old: &str| new.unwrap_or(old).to_string();
    let mut u = stored.clone();
    u.email = or(c.email, &stored.email);
    u.first_name = or(c.first_name, &stored.first_name);
    u.last_name = or(c.last_name, &stored.last_name);
    u.password_hash = or(c.password_hash, &stored.password_hash);
    u.status = if c.accepts_invite && stored.status == "invited" {
        "active".into()
    } else {
        or(c.status, &stored.status)
    };
    u.email_verified = c.proven_address == Some(u.email.as_str())
        || (stored.email_verified && stored.email == u.email);
    u.token_version += i64::from(raise != Raise::No);
    if u.password_hash != stored.password_hash {
        u.failed_sign_ins = 0;
        u.locked_until = 0;
    }
    u
}
