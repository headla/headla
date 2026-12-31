//! The variables of email.

use super::var;
use crate::config::mail_from;
use headla_mail::Mode;
use std::path::PathBuf;

/// `HEADLA_MAIL` and `HEADLA_MAIL_DIR`: where email goes.
pub fn mail_mode() -> Mode {
    mail_from(
        var("HEADLA_MAIL").as_deref(),
        var("HEADLA_MAIL_DIR").as_deref(),
    )
}

/// `HEADLA_MAIL_TEMPLATES`: the folder of the email texts; None when it is not set or blank.
pub fn mail_templates() -> Option<PathBuf> {
    var("HEADLA_MAIL_TEMPLATES")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
}
