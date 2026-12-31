//! Self-test steps of the mail domain: Email flows: the invitation, the password reset and the change of the email address.
//! The modules and the lists of steps are written from the files of this folder at build time (`headla-registry-build`): a new step is a new file here.

include!(concat!(env!("OUT_DIR"), "/steps_mail.rs"));
