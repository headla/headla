//! Self-test steps of the auth domain: Sign-in and what a person keeps after it: the error answers, the sign-in page, the session cookie, sessions, API tokens, two-factor and the first-run setup.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_auth.rs"));
