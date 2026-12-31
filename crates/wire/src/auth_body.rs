//! The bodies the sign-in and the account of a person send: signing in, choosing a password, changing the password or the email
//! address, and the proofs two-factor sign-in asks for. Every one holds a password, a code or a link secret, so none prints them.

use crate::auth::Proof;
use serde::{Deserialize, Serialize};

/// A `{:?}` that shows the fields that hold nothing secret and writes `[redacted]` for the others.
macro_rules! debug_without_secrets {
    ($name:ident { shown: [$($shown:ident),*], hidden: [$($hidden:ident),*] }) => {
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($name))
                    $(.field(stringify!($shown), &self.$shown))*
                    $(.field(stringify!($hidden), &"[redacted]"))*
                    .finish()
            }
        }
    };
}

/// `POST /auth/login`.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Login {
    pub email: String,
    pub password: String,
    /// `cookie`: the refresh token comes as an `HttpOnly` cookie, never in the answer (the web admin); left out for scripts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// "Keep me signed in" (left out: yes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remember: Option<bool>,
    /// The authenticator or recovery code, for an account with two-factor sign-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub otp: Option<String>,
}

/// `POST /auth/password/forgot`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Forgot {
    pub email: String,
}

/// `POST /auth/password/set`: the secret of the emailed link and the password chosen.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SetPassword {
    pub token: String,
    pub password: String,
}

/// `POST /auth/password/change`.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ChangePassword {
    pub current_password: String,
    pub new_password: String,
}

/// `POST /auth/email/change`: the new address, and the proof of who is asking.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ChangeEmail {
    pub new_email: String,
    pub password: String,
    pub code: String,
}

/// `POST /auth/email/confirm`: the secret of the link sent to the new address.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ConfirmEmail {
    pub token: String,
}

/// A proof with the wish to sign the person's other sessions out too (`POST /auth/2fa/codes`). `POST /auth/2fa/disable` signs them
/// out in any case (#781) and takes the password and the code alone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Reauth {
    #[serde(flatten)]
    pub proof: Proof,
    #[serde(default)]
    pub end_other_sessions: bool,
}

/// `POST /auth/2fa/enable`: the code of the authenticator. Turning it on signs the other sessions out in any case (#781), so the
/// body asks nothing about them (#896); an `end_other_sessions` field an older client may still send is ignored (#894).
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct EnableTwoFactor {
    pub code: String,
}

debug_without_secrets!(Login {
    shown: [email, session, remember],
    hidden: [password, otp]
});
debug_without_secrets!(SetPassword {
    shown: [],
    hidden: [token, password]
});
debug_without_secrets!(ChangePassword {
    shown: [],
    hidden: [current_password, new_password]
});
debug_without_secrets!(ChangeEmail {
    shown: [new_email],
    hidden: [password, code]
});
debug_without_secrets!(ConfirmEmail {
    shown: [],
    hidden: [token]
});
debug_without_secrets!(EnableTwoFactor {
    shown: [],
    hidden: [code]
});

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip<T: Serialize + for<'a> Deserialize<'a>>(recorded: &str) -> T {
        let shape: T = serde_json::from_str(recorded).unwrap();
        assert_eq!(serde_json::to_string(&shape).unwrap(), recorded);
        shape
    }

    #[test]
    fn a_sign_in_is_written_as_the_admin_sends_it() {
        let web: Login = round_trip(
            r#"{"email":"a@b.c","password":"correct horse","session":"cookie","remember":true,"otp":"123456"}"#,
        );
        assert_eq!(web.session.as_deref(), Some("cookie"));
        let plain: Login =
            round_trip(r#"{"email":"a@b.c","password":"correct horse","remember":false}"#);
        assert!(plain.otp.is_none() && plain.remember == Some(false));
        let bare: Login = serde_json::from_str("{}").unwrap();
        assert!(
            bare.remember.is_none() && bare.email.is_empty(),
            "a missing field is empty"
        );
    }

    #[test]
    fn the_account_bodies_are_written_as_recorded() {
        let _: Forgot = round_trip(r#"{"email":"a@b.c"}"#);
        let _: SetPassword = round_trip(r#"{"token":"t0k3n","password":"a long password"}"#);
        let _: ChangePassword =
            round_trip(r#"{"current_password":"old one","new_password":"new one"}"#);
        let _: ChangeEmail = round_trip(r#"{"new_email":"n@b.c","password":"pw","code":"123456"}"#);
        let _: ConfirmEmail = round_trip(r#"{"token":"t0k3n"}"#);
        let _: EnableTwoFactor = round_trip(r#"{"code":"123456"}"#);
        // An older client still sends `end_other_sessions` (#894): the body reads, and the field is dropped.
        let old: EnableTwoFactor =
            serde_json::from_str(r#"{"code":"123456","end_other_sessions":false}"#).unwrap();
        assert_eq!(serde_json::to_string(&old).unwrap(), r#"{"code":"123456"}"#);
        let r: Reauth =
            round_trip(r#"{"password":"pw","code":"123456","end_other_sessions":false}"#);
        assert_eq!(r.proof.code, "123456");
    }

    #[test]
    fn no_body_with_a_secret_prints_it() {
        let shown = [
            format!(
                "{:?}",
                Login {
                    password: "hunter2hunter2".into(),
                    ..Login::default()
                }
            ),
            format!(
                "{:?}",
                SetPassword {
                    token: "hunter2hunter2".into(),
                    ..SetPassword::default()
                }
            ),
            format!(
                "{:?}",
                ChangePassword {
                    new_password: "hunter2hunter2".into(),
                    ..ChangePassword::default()
                }
            ),
            format!(
                "{:?}",
                ChangeEmail {
                    code: "hunter2hunter2".into(),
                    ..ChangeEmail::default()
                }
            ),
            format!(
                "{:?}",
                ConfirmEmail {
                    token: "hunter2hunter2".into()
                }
            ),
            format!(
                "{:?}",
                EnableTwoFactor {
                    code: "hunter2hunter2".into(),
                }
            ),
            format!(
                "{:?}",
                Reauth {
                    proof: Proof {
                        password: "hunter2hunter2".into(),
                        code: String::new()
                    },
                    ..Reauth::default()
                }
            ),
        ];
        for text in shown {
            assert!(!text.contains("hunter2"), "{text}");
        }
    }
}
