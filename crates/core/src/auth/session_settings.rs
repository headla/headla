//! The session timeouts, enforced on the server (OWASP Session Management Cheat Sheet,
//! "Session Expiration"; OWASP ASVS 5.0.0 V7.3.1 and V7.3.2): an idle timeout, an absolute
//! timeout counted from sign-in, and a shorter absolute timeout for a person who did not
//! tick "Keep me signed in".

use crate::error::FieldError;
use crate::settings::values::{add_visible, take_in_range, touched, whole_number};
use serde_json::{json, Map, Value};

/// The names of the session settings as the API shows and changes them.
pub const SESSION_FIELDS: [&str; 3] = [
    "session_idle_hours",
    "session_absolute_days",
    "session_unremembered_hours",
];

/// Bounds: idle hours, absolute days, hours without "keep me signed in".
pub const IDLE_HOURS: std::ops::RangeInclusive<u32> = 1..=720;
pub const ABSOLUTE_DAYS: std::ops::RangeInclusive<u32> = 1..=365;
pub const UNREMEMBERED_HOURS: std::ops::RangeInclusive<u32> = 1..=168;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionSettings {
    /// A session without activity for this many hours ends (default 24).
    pub idle_hours: u32,
    /// A session ends this many days after sign-in, however active it is (default 30).
    pub absolute_days: u32,
    /// The absolute timeout, in hours, of a sign-in without "Keep me signed in" (default 12).
    pub unremembered_hours: u32,
}

impl Default for SessionSettings {
    fn default() -> SessionSettings {
        SessionSettings {
            idle_hours: 24,
            absolute_days: 30,
            unremembered_hours: 12,
        }
    }
}

impl SessionSettings {
    /// Seconds without activity after which a session ends.
    pub fn idle_secs(&self) -> u64 {
        u64::from(self.idle_hours) * 3600
    }

    /// Seconds from sign-in after which a session ends, whatever it does.
    pub fn absolute_secs(&self, remembered: bool) -> u64 {
        if remembered {
            u64::from(self.absolute_days) * 86_400
        } else {
            u64::from(self.unremembered_hours) * 3600
        }
    }

    /// Add the visible session settings to `out`.
    pub fn add_to_json(&self, visible: &[&str], out: &mut Map<String, Value>) {
        let all = [
            ("session_idle_hours", json!(self.idle_hours)),
            ("session_absolute_days", json!(self.absolute_days)),
            ("session_unremembered_hours", json!(self.unremembered_hours)),
        ];
        add_visible(visible, all, out);
    }
}

/// A change to the session settings; None leaves a value as it is.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct SessionPatch {
    pub idle_hours: Option<u32>,
    pub absolute_days: Option<u32>,
    pub unremembered_hours: Option<u32>,
}

fn bad(field: &str, message: &str) -> FieldError {
    FieldError::new(field, message)
}

impl SessionPatch {
    /// Read one setting from a request body.
    pub fn set(&mut self, key: &str, v: &Value) -> Result<(), &'static str> {
        let n = whole_number(v)?;
        match key {
            "session_idle_hours" => self.idle_hours = Some(n),
            "session_absolute_days" => self.absolute_days = Some(n),
            _ => self.unremembered_hours = Some(n),
        }
        Ok(())
    }

    /// The grant columns this change touches.
    pub fn fields(&self) -> Vec<&'static str> {
        touched(
            &SESSION_FIELDS,
            &[
                self.idle_hours.is_some(),
                self.absolute_days.is_some(),
                self.unremembered_hours.is_some(),
            ],
        )
    }

    /// The settings after this change; what is not valid is added to `errors`.
    pub fn apply(
        &self,
        current: &SessionSettings,
        errors: &mut Vec<FieldError>,
    ) -> SessionSettings {
        let mut out = *current;
        take_in_range(
            "session_idle_hours",
            self.idle_hours,
            &IDLE_HOURS,
            &mut out.idle_hours,
            errors,
        );
        take_in_range(
            "session_absolute_days",
            self.absolute_days,
            &ABSOLUTE_DAYS,
            &mut out.absolute_days,
            errors,
        );
        take_in_range(
            "session_unremembered_hours",
            self.unremembered_hours,
            &UNREMEMBERED_HOURS,
            &mut out.unremembered_hours,
            errors,
        );
        if out.unremembered_hours > out.absolute_days * 24 && errors.is_empty() {
            errors.push(bad(
                "session_unremembered_hours",
                "Cannot be longer than the absolute timeout.",
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_a_day_of_idle_thirty_days_and_twelve_hours() {
        let s = SessionSettings::default();
        assert_eq!(
            (s.idle_secs(), s.absolute_secs(true), s.absolute_secs(false)),
            (86_400, 2_592_000, 43_200)
        );
    }

    #[test]
    fn a_change_is_checked_field_by_field() {
        let mut p = SessionPatch::default();
        for (k, v) in [
            ("session_idle_hours", 0),
            ("session_absolute_days", 400),
            ("session_unremembered_hours", 169),
        ] {
            assert!(p.set(k, &json!(v)).is_ok());
        }
        let mut errors = vec![];
        let out = p.apply(&SessionSettings::default(), &mut errors);
        let fields: Vec<&str> = errors.iter().map(|e| e.field.as_str()).collect();
        assert_eq!(fields, SESSION_FIELDS);
        assert_eq!(
            out,
            SessionSettings::default(),
            "nothing invalid is applied"
        );
        assert!(SessionPatch::default()
            .set("session_idle_hours", &json!("x"))
            .is_err());
        assert!(SessionPatch::default()
            .set("session_idle_hours", &json!(-1))
            .is_err());
    }

    #[test]
    fn the_unremembered_timeout_cannot_exceed_the_absolute_one() {
        let mut p = SessionPatch::default();
        let _ = p.set("session_absolute_days", &json!(1));
        let _ = p.set("session_unremembered_hours", &json!(48));
        let mut errors = vec![];
        p.apply(&SessionSettings::default(), &mut errors);
        assert_eq!(errors.len(), 1);
        let mut ok = SessionPatch::default();
        let _ = ok.set("session_idle_hours", &json!(2));
        let mut none = vec![];
        assert_eq!(
            ok.apply(&SessionSettings::default(), &mut none).idle_hours,
            2
        );
        assert!(none.is_empty());
        assert_eq!(ok.fields(), ["session_idle_hours"]);
    }
}
