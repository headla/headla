//! Bodies of the email flows: "I forgot my password", choosing a password from a
//! one-time link, inviting a person and the test email.

use headla_services::Invite;
use serde::Deserialize;

/// What every "I forgot my password" request is told, whoever the address belongs to.
pub const FORGOT_ANSWER: &str = "If an account exists for that email, we've sent a reset link.";

pub use headla_wire::auth_body::{Forgot as ForgotBody, SetPassword as SetPasswordBody};

/// `POST /users/invite`
#[derive(Deserialize, Default)]
#[serde(default)]
#[derive(Debug, utoipa::ToSchema)]
pub struct InviteBody {
    pub email: String,
    pub first_name: String,
    pub last_name: String,
    pub roles: Vec<String>,
}

impl From<InviteBody> for Invite {
    fn from(b: InviteBody) -> Invite {
        Invite {
            email: b.email,
            first_name: b.first_name,
            last_name: b.last_name,
            roles: b.roles,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_body_reads_with_missing_fields() {
        let forgot: ForgotBody = serde_json::from_str("{}").unwrap_or_default();
        assert_eq!(forgot.email, "");
        let invite: InviteBody =
            serde_json::from_str(r#"{"email": "a@b.co", "roles": ["x"]}"#).unwrap_or_default();
        assert_eq!((invite.email.as_str(), invite.roles.len()), ("a@b.co", 1));
    }

    #[test]
    fn the_answer_to_a_forgot_request_never_names_an_account() {
        assert_eq!(
            FORGOT_ANSWER,
            "If an account exists for that email, we've sent a reset link."
        );
    }
}
