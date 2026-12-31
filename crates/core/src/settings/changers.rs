//! Who changes each project setting (issue #1850): a setting through which somebody could sign in as another person, or read a link sent to
//! them, is changed by an administrator only; any other one with the `update` right on `headla:settings`. This is the one list of it, with the
//! reason for each setting. It is as long as [`FIELDS`], so a new setting does not compile before it says who changes it, and a setting the
//! list does not know is an administrator's.

use super::{Settings, SettingsPatch, FIELDS};

/// Who changes a setting, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Changer {
    /// Whoever holds the `update` right on it.
    Grant(&'static str),
    /// An administrator only.
    Administrator(&'static str),
}

use Changer::{Administrator, Grant};

/// Who changes each setting, by the name a grant gives it (`smtp_password_set` is the password of the mail server).
pub const CHANGERS: [(&str, Changer); FIELDS.len()] = [
    ("project_name", Grant("A text of pages and messages; it is written as text, never as a link.")),
    ("default_language", Grant("The language of texts.")),
    ("default_time_zone", Grant("How times are written.")),
    ("signin_image_url", Grant("A picture beside the sign-in form; it runs nothing and gets nothing that is typed.")),
    ("signin_image_side", Grant("Where that picture stands.")),
    ("password_min_length", Grant("Never below the 15 characters that Headla asks for, and no password that is set changes.")),
    ("check_breached_passwords", Grant("One more check of new passwords; the list of common ones is always asked.")),
    ("two_factor_offer_closed", Grant("Hides an offer; it turns no second factor off.")),
    ("session_idle_hours", Grant("How long a person's own session lasts, within fixed bounds.")),
    ("session_absolute_days", Grant("How long a person's own session lasts, within fixed bounds.")),
    ("session_unremembered_hours", Grant("How long a person's own session lasts, within fixed bounds.")),
    ("account_lock_failures", Grant("Within fixed bounds, and the limit of tries for each address stays.")),
    ("account_lock_minutes", Grant("Within fixed bounds, and the limit of tries for each address stays.")),
    ("smtp_host", Administrator("The mail server reads every reset link and invite.")),
    ("smtp_port", Administrator("Another port can be another server on the same machine.")),
    ("smtp_security", Administrator("Without encryption the network reads the links.")),
    ("smtp_username", Administrator("Another account of the mail server can keep a copy of what it sends.")),
    ("smtp_password_set", Administrator("With the user name it chooses the account of the mail server.")),
    ("mail_from", Administrator("Answers and returned messages, with the link in them, go to this address.")),
    ("keep_camera_data", Grant("What is kept of a photo; it opens no account and no link.")),
];

/// Is `field` (by the name a grant gives it) changed by administrators only?
pub fn needs_administrator(field: &str) -> bool {
    let of = CHANGERS.iter().find(|(name, _)| *name == field);
    !matches!(of, Some((_, Grant(_))))
}

impl SettingsPatch {
    /// The first setting this change would give another value and that only an administrator changes. A setting sent as it is counts as no
    /// change; a value that is not valid does not, nor does a password that is sent: nobody is told whether it is the saved one.
    pub fn for_administrators(&self, current: &Settings) -> Option<&'static str> {
        let (after, errors) = self.outcome(current);
        let (old, new) = (current.to_json(&FIELDS), after.to_json(&FIELDS));
        let password = matches!(self.mail.password, Some(Some(_)));
        self.fields().into_iter().find(|f| {
            let differs = old[f] != new[f] || errors.iter().any(|e| e.field == *f);
            needs_administrator(f) && (differs || (password && *f == "smtp_password_set"))
        })
    }
}

#[cfg(test)]
#[path = "changers_tests.rs"]
mod tests;
