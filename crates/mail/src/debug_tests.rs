//! `{:?}` never writes a secret (issue #91): a key, a keyring, a box, a sealed message and a mailer.

use crate::*;
use headla_secrets::{Keyring, SecretBox};
use std::sync::Arc;

const SECRET: &[u8] = b"S3CR3T-sentinel-0123456789abcdef";
const TEXT: &str = "S3CR3T-sentinel-0123456789abcdef";

/// The one-line and the pretty form of `v`, after checking that neither writes the secret, as text or as hex.
fn printed<T: std::fmt::Debug>(v: &T) -> Vec<String> {
    let shown = vec![format!("{v:?}"), format!("{v:#?}")];
    for s in &shown {
        assert!(
            !s.contains(TEXT) && !s.contains("533343523354"),
            "a secret was printed: {s}"
        );
    }
    shown
}

#[test]
fn a_key_a_keyring_and_a_box_print_ids_and_never_a_secret() {
    let ring = Keyring::new(SECRET, &[b"another sentinel, long enough....."]);
    printed(ring.current());
    printed(&ring);
    let sealed_box = SecretBox::with_keys(&ring, "smtp-password");
    let shown = printed(&sealed_box);
    assert!(shown[0].contains("SecretBox"), "{}", shown[0]);
    assert!(printed(ring.current())[0].contains(ring.current().id()));
}

#[test]
fn a_queued_message_prints_without_its_sealed_variables_and_a_mailer_prints_its_name_only() {
    let job = SendMail {
        message_id: "m1".into(),
        to: "ann@example.com".into(),
        template: "reset".into(),
        lang: "en".into(),
        sealed: format!("v2:abcd1234:{TEXT}"),
    };
    let shown = printed(&job);
    assert!(shown[0].contains("ann@example.com") && shown[0].contains("reset"));
    let source: SettingsSource = Arc::new(|| Box::pin(async { Ok(Default::default()) }));
    let mailer = Mailer::new(Mode::Smtp, SECRET, None, source);
    printed(&mailer);
}
