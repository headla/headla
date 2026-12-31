//! The account lock (OWASP ASVS 5.0.0 V6.3.1 and V6.3.2; NIST SP 800-63B section 5.2.2): after a number of failed
//! sign-ins of one account, from any address and with a password or a two-factor code, the account refuses sign-in
//! for a number of minutes. The settings and their checks are here, and the time a lock lasts; counting and the
//! answers are the services' job (`services/src/auth/lock.rs`).

use crate::error::FieldError;
use crate::settings::values::{add_visible, take_in_range, touched, whole_number};
use serde_json::{json, Map, Value};

/// The names of the lock settings as the API shows and changes them.
pub const LOCK_FIELDS: [&str; 2] = ["account_lock_failures", "account_lock_minutes"];

/// Failed sign-ins that lock an account (default 10).
pub const FAILURES: std::ops::RangeInclusive<u32> = 3..=100;
/// Minutes an account stays locked (default 15; at most a day).
pub const MINUTES: std::ops::RangeInclusive<u32> = 1..=1440;

/// Failed sign-ins that lock an account when the project sets no other number.
const DEFAULT_FAILURES: u32 = 10;
/// Minutes an account stays locked when the project sets no other number.
const DEFAULT_MINUTES: u32 = 15;

/// The account lock settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LockSettings {
    /// Failed sign-ins of one account that lock it.
    pub failures: u32,
    /// How long the lock lasts.
    pub minutes: u32,
}

impl Default for LockSettings {
    fn default() -> LockSettings {
        LockSettings {
            failures: DEFAULT_FAILURES,
            minutes: DEFAULT_MINUTES,
        }
    }
}

impl LockSettings {
    /// Seconds a lock lasts.
    pub fn lock_secs(&self) -> u64 {
        u64::from(self.minutes) * 60
    }

    /// Add the visible lock settings to `out`.
    pub fn add_to_json(&self, visible: &[&str], out: &mut Map<String, Value>) {
        let all = [
            ("account_lock_failures", json!(self.failures)),
            ("account_lock_minutes", json!(self.minutes)),
        ];
        add_visible(visible, all, out);
    }
}

/// A change to the lock settings; None leaves a value as it is.
#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct LockPatch {
    pub failures: Option<u32>,
    pub minutes: Option<u32>,
}

impl LockPatch {
    /// Read one setting from a request body.
    pub fn set(&mut self, key: &str, v: &Value) -> Result<(), &'static str> {
        let n = whole_number(v)?;
        match key {
            "account_lock_failures" => self.failures = Some(n),
            _ => self.minutes = Some(n),
        }
        Ok(())
    }

    /// The settings this change touches.
    pub fn fields(&self) -> Vec<&'static str> {
        touched(
            &LOCK_FIELDS,
            &[self.failures.is_some(), self.minutes.is_some()],
        )
    }

    /// The settings after this change; a value outside its range is added to `errors` and not applied.
    pub fn apply(&self, current: &LockSettings, errors: &mut Vec<FieldError>) -> LockSettings {
        let mut out = *current;
        let failures = &mut out.failures;
        take_in_range(
            "account_lock_failures",
            self.failures,
            &FAILURES,
            failures,
            errors,
        );
        let minutes = &mut out.minutes;
        take_in_range(
            "account_lock_minutes",
            self.minutes,
            &MINUTES,
            minutes,
            errors,
        );
        out
    }
}

/// Seconds left on a lock that ends at `locked_until` (Unix seconds; 0 = not locked) at time `now`.
pub fn lock_left(locked_until: i64, now: u64) -> u64 {
    let now = i64::try_from(now).unwrap_or(i64::MAX);
    u64::try_from(locked_until.saturating_sub(now)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_ten_failures_and_fifteen_minutes() {
        let s = LockSettings::default();
        assert_eq!((s.failures, s.minutes, s.lock_secs()), (10, 15, 900));
    }

    #[test]
    fn a_change_outside_its_range_is_refused_field_by_field() {
        let mut p = LockPatch::default();
        assert!(p.set("account_lock_failures", &json!(2)).is_ok());
        assert!(p.set("account_lock_minutes", &json!(1441)).is_ok());
        assert_eq!(p.fields(), LOCK_FIELDS, "both settings are touched");
        let mut errors = vec![];
        let out = p.apply(&LockSettings::default(), &mut errors);
        let fields: Vec<&str> = errors.iter().map(|e| e.field.as_str()).collect();
        assert_eq!(fields, LOCK_FIELDS);
        assert_eq!(out, LockSettings::default(), "nothing invalid is applied");
    }

    #[test]
    fn the_edges_of_the_ranges_are_accepted() {
        let p = LockPatch {
            failures: Some(100),
            minutes: Some(1),
        };
        let mut errors = vec![];
        let out = p.apply(&LockSettings::default(), &mut errors);
        assert!(errors.is_empty());
        assert_eq!((out.failures, out.minutes), (100, 1));
        let low = LockPatch {
            failures: Some(3),
            minutes: Some(1440),
        };
        let out = low.apply(&LockSettings::default(), &mut errors);
        assert!(errors.is_empty());
        assert_eq!((out.failures, out.minutes), (3, 1440));
    }

    #[test]
    fn a_value_that_is_not_a_whole_number_is_refused() {
        let mut p = LockPatch::default();
        assert!(p.set("account_lock_failures", &json!("10")).is_err());
        assert!(p.set("account_lock_minutes", &json!(-5)).is_err());
        assert!(p.fields().is_empty());
    }

    #[test]
    fn a_lock_counts_down_to_zero_and_then_is_free() {
        assert_eq!(lock_left(1_000 + 900, 1_000), 900);
        assert_eq!(lock_left(1_000, 1_000), 0);
        assert_eq!(lock_left(0, 1_000), 0, "0 means never locked");
        assert_eq!(lock_left(1_000, 1_500), 0);
    }
}
