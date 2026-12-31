//! What can go wrong in the mail crate.

use headla_jobs::JobError;
use headla_secrets::SecretError;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MailError {
    /// A template that does not exist, a variable it needs that was not given, or a bad name.
    #[error("template: {0}")]
    Template(String),
    /// A message that can't be sealed or opened (a wrong key, damaged text).
    #[error("sealed message: {0}")]
    Sealed(String),
    /// Email is not set up (no server or no from address).
    #[error("email is not set up: {0}")]
    NotConfigured(String),
    /// The server said no for good (a bad address, a refused login).
    #[error("the mail server refused the message: {0}")]
    Refused(String),
    /// The server could not be reached or answered with a passing problem.
    #[error("the mail server could not be reached: {0}")]
    Unreachable(String),
    #[error("could not write the message: {0}")]
    Write(String),
}

impl From<SecretError> for MailError {
    fn from(e: SecretError) -> MailError {
        match e {
            SecretError::Sealed(why) => MailError::Sealed(why),
        }
    }
}

impl From<MailError> for JobError {
    /// Only a problem that may pass is worth running the job again for.
    fn from(e: MailError) -> JobError {
        match e {
            MailError::Unreachable(_) | MailError::Write(_) => JobError::retry(e),
            _ => JobError::fatal(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_passing_problems_are_retried() {
        let retry = |e: MailError| matches!(JobError::from(e), JobError::Retry(_));
        assert!(retry(MailError::Unreachable("timeout".into())));
        assert!(retry(MailError::Write("disk full".into())));
        assert!(!retry(MailError::Refused("no such user".into())));
        assert!(!retry(MailError::Template("missing".into())));
        assert!(!retry(MailError::NotConfigured("host".into())));
        assert!(!retry(MailError::Sealed("bad".into())));
    }
}
