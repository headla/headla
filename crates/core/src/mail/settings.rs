//! The email settings: where Headla sends mail through (an SMTP server) and from
//! which address. The password is stored encrypted (the service does that) and
//! is never sent back to anyone: the API only says whether one is set.

use crate::error::FieldError;
use crate::settings::values::{add_visible, touched};
use serde_json::{json, Map, Value};

/// The names of the email settings as the API shows and changes them. The
/// password is `smtp_password` when it is set (write only) and
/// `smtp_password_set` when it is read; both use the grant column
/// `smtp_password_set`.
pub const MAIL_FIELDS: [&str; 6] = [
    "smtp_host",
    "smtp_port",
    "smtp_security",
    "smtp_username",
    "smtp_password_set",
    "mail_from",
];

/// How the connection to the SMTP server is secured.
pub const SMTP_SECURITY: [&str; 3] = ["none", "starttls", "tls"];

/// Longest host name, user name and address accepted.
pub const MAX_MAIL_TEXT_LEN: usize = 254;

/// Longest password of the mail server accepted, in characters.
pub const MAX_MAIL_PASSWORD_LEN: usize = 256;

#[derive(Clone, PartialEq)]
pub struct MailSettings {
    /// The SMTP server; empty = email is not set up.
    pub host: String,
    pub port: u16,
    /// One of [`SMTP_SECURITY`]: `none`, `starttls` (port 587) or `tls` (port 465).
    pub security: String,
    pub username: String,
    /// The password, encrypted with a key from the server secret (None = none set).
    pub password_enc: Option<String>,
    /// The address mail comes from: `team@example.com` or `Team <team@example.com>`.
    pub from: String,
}

impl std::fmt::Debug for MailSettings {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailSettings")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("security", &self.security)
            .field("username", &self.username)
            .field("password_enc", &"[redacted]")
            .field("from", &self.from)
            .finish()
    }
}

impl Default for MailSettings {
    fn default() -> MailSettings {
        MailSettings {
            host: String::new(),
            port: 587,
            security: "starttls".into(),
            username: String::new(),
            password_enc: None,
            from: String::new(),
        }
    }
}

impl MailSettings {
    /// Can mail be sent: there is a server and a from address.
    pub fn is_ready(&self) -> bool {
        !self.host.is_empty() && !self.from.is_empty()
    }

    /// Add the visible email settings to `out`.
    pub fn add_to_json(&self, visible: &[&str], out: &mut Map<String, Value>) {
        let all = [
            ("smtp_host", json!(self.host)),
            ("smtp_port", json!(self.port)),
            ("smtp_security", json!(self.security)),
            ("smtp_username", json!(self.username)),
            ("smtp_password_set", json!(self.password_enc.is_some())),
            ("mail_from", json!(self.from)),
        ];
        add_visible(visible, all, out);
    }
}

/// A change to the email settings; None leaves a value as it is.
#[derive(Default, Clone, PartialEq)]
pub struct MailPatch {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub security: Option<String>,
    pub username: Option<String>,
    /// Some(Some(text)) sets a password, Some(None) removes it.
    pub password: Option<Option<String>>,
    pub from: Option<String>,
}

impl std::fmt::Debug for MailPatch {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailPatch")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("security", &self.security)
            .field("username", &self.username)
            .field("password", &"[redacted]")
            .field("from", &self.from)
            .finish()
    }
}

fn bad(field: &str, message: &str) -> FieldError {
    FieldError::new(field, message)
}

/// Text without control characters (no new lines in a header).
fn plain(text: &str) -> bool {
    !text.chars().any(char::is_control)
}

/// A from address: `a@b.c` or `Name <a@b.c>`.
pub fn check_from(from: &str) -> Result<String, String> {
    let from = from.trim();
    if from.is_empty() {
        return Ok(String::new());
    }
    let address = match (from.rfind('<'), from.strip_suffix('>')) {
        (Some(open), Some(inner)) => &inner[open + 1..],
        _ => from,
    };
    let (user, host) = address.split_once('@').unwrap_or(("", ""));
    let fine = plain(from)
        && from.len() <= MAX_MAIL_TEXT_LEN
        && !user.is_empty()
        && host.contains('.')
        && !address.contains(char::is_whitespace)
        && !host.contains('@');
    if fine {
        Ok(from.to_string())
    } else {
        Err("Use an address such as team@example.com or Team <team@example.com>.".into())
    }
}

/// A server name: letters, digits, dots and dashes (or an address).
fn check_host(host: &str) -> Result<String, String> {
    let host = host.trim();
    let fine = host.len() <= MAX_MAIL_TEXT_LEN
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'));
    if fine {
        Ok(host.to_string())
    } else {
        Err("Use the server's name, such as smtp.example.com.".into())
    }
}

impl MailPatch {
    /// Read one setting from a request body. Returns what is wrong, if anything.
    pub fn set(&mut self, key: &str, v: &Value) -> Result<(), &'static str> {
        let text = || v.as_str().map(String::from).ok_or("Must be text.");
        match key {
            "smtp_host" => self.host = Some(text()?),
            "smtp_security" => self.security = Some(text()?),
            "smtp_username" => self.username = Some(text()?),
            "mail_from" => self.from = Some(text()?),
            "smtp_port" => {
                let port = v.as_u64().and_then(|n| u16::try_from(n).ok());
                self.port = Some(port.ok_or("Must be a whole number from 1 to 65535.")?);
            }
            // An empty text leaves the password alone; null removes it.
            _ if v.is_null() => self.password = Some(None),
            _ => match text()? {
                t if t.is_empty() => {}
                t => self.password = Some(Some(t)),
            },
        }
        Ok(())
    }

    /// The grant columns this change touches.
    pub fn fields(&self) -> Vec<&'static str> {
        touched(
            &MAIL_FIELDS,
            &[
                self.host.is_some(),
                self.port.is_some(),
                self.security.is_some(),
                self.username.is_some(),
                self.password.is_some(),
                self.from.is_some(),
            ],
        )
    }

    /// The settings after this change; what is not valid is added to `errors`.
    /// A new password is not applied here (the service encrypts it); a removed one is.
    pub fn apply(&self, current: &MailSettings, errors: &mut Vec<FieldError>) -> MailSettings {
        let mut out = current.clone();
        let mut keep =
            |field: &str, checked: Result<String, String>, slot: &mut String| match checked {
                Ok(v) => *slot = v,
                Err(m) => errors.push(bad(field, &m)),
            };
        if let Some(v) = &self.host {
            keep("smtp_host", check_host(v), &mut out.host);
        }
        if let Some(v) = &self.username {
            let fine = plain(v) && v.len() <= MAX_MAIL_TEXT_LEN;
            let checked = fine.then(|| v.trim().to_string());
            keep(
                "smtp_username",
                checked.ok_or("Not a valid user name.".into()),
                &mut out.username,
            );
        }
        if let Some(v) = &self.from {
            keep("mail_from", check_from(v), &mut out.from);
        }
        match &self.security {
            Some(v) if SMTP_SECURITY.contains(&v.as_str()) => out.security = v.clone(),
            Some(_) => errors.push(bad("smtp_security", "Must be none, starttls or tls.")),
            None => {}
        }
        match self.port {
            Some(0) => errors.push(bad("smtp_port", "Must be a whole number from 1 to 65535.")),
            Some(p) => out.port = p,
            None => {}
        }
        if self.password == Some(None) {
            out.password_enc = None;
        }
        out
    }
}

#[cfg(test)]
#[path = "mail_settings_tests.rs"]
mod tests;
