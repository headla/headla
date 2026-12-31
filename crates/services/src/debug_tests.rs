//! `{:?}` never writes a secret (issue #91): the tokens of a sign-in, the password of a sign-in request, a proof, a new or
//! patched user and a two-factor enrolment.

use crate::auth::reauth::Proof;
use crate::auth::twofactor::Enrollment;
use crate::auth::{Changed, Rotation, SignInRequest, Tokens};
use crate::users::{NewUser, UserPatch};

const SECRET: &str = "S3CR3T-sentinel-9f3a";

fn clean<T: std::fmt::Debug>(v: &T) {
    for shown in [format!("{v:?}"), format!("{v:#?}")] {
        assert!(!shown.contains(SECRET), "a secret was printed: {shown}");
    }
}

#[test]
fn the_tokens_of_a_sign_in_print_without_the_access_or_the_refresh_token() {
    let rotation = Rotation {
        refresh_token: SECRET.into(),
        refresh_secs: 60,
        persistent: false,
    };
    clean(&rotation);
    clean(&Tokens {
        access_token: SECRET.into(),
        expires: 1,
        refresh_token: SECRET.into(),
        refresh_secs: 60,
        persistent: false,
    });
    clean(&Changed {
        access_token: SECRET.into(),
        expires: 1,
        refresh: rotation,
    });
}

#[test]
fn a_sign_in_request_a_proof_and_a_new_user_print_without_their_passwords_and_codes() {
    clean(&SignInRequest {
        email: "ann@example.com",
        password: SECRET,
        otp: Some(SECRET),
        remember: false,
    });
    clean(&Proof {
        password: SECRET,
        code: SECRET,
    });
    clean(&NewUser {
        email: "ann@example.com".into(),
        password: SECRET.into(),
        first_name: String::new(),
        last_name: String::new(),
        roles: vec![],
    });
    clean(&UserPatch {
        password: Some(SECRET.into()),
        ..Default::default()
    });
}

#[test]
fn an_enrolment_prints_without_the_secret() {
    // The secret of a new API token: `the_secret_is_shown_once_and_only_its_digest_is_stored` (`api_tokens_tests.rs`) prints
    // a token made by the service (issue #533).
    clean(&Enrollment {
        secret: SECRET.into(),
        uri: format!("otpauth://totp/Headla:ann?secret={SECRET}"),
        qr_svg: format!("<svg>{SECRET}</svg>"),
    });
}
