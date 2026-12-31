//! `headla secret rotate`: seal everything again under the current key.
//!
//! The operator sets the new secret as `HEADLA_SECRET` and the one it replaces in
//! `HEADLA_SECRET_PREVIOUS` (or lists both in `HEADLA_KEYRING_FILE`), runs this command once, and
//! then removes the previous secret. Everything sealed (the SMTP password, two-factor secrets,
//! the client secrets of the sign-in providers, the signing keys of the webhooks, messages waiting to be sent) is opened with whichever key of the keyring sealed it and sealed
//! again with the current one, in one database transaction together with an activity entry
//! (`secret_rotated`, which names the key ids and the version of the sealed format, never a secret), so a rotation is all or nothing
//! (NIST SP 800-57 Part 1 Rev. 5 section 5.3; OWASP Cryptographic Storage Cheat Sheet, "Key
//! Lifetimes and Rotation"; OWASP Logging Cheat Sheet: log "use or rotation of cryptographic keys").
//!
//! After an update of Headla that brings a new version of the sealed format, the same command with the same secret moves everything
//! to that version.

use crate::output::{say, warn};
use crate::{start, Config};
use headla_core::{Audit, Caller};
use headla_db::{rotate_sealed, Resealed, Sealed};
use headla_secrets::{Keyring, SecretBox};
use serde_json::json;

/// The function that seals a value of each kind again, with the keys of `keys`.
pub fn reseal_with(keys: &Keyring) -> impl Fn(Sealed, &str) -> Result<String, String> + Sync {
    let (smtp, totp, jobs, provider, webhook) = (
        SecretBox::with_keys(keys, "smtp-password"),
        SecretBox::with_keys(keys, "totp-secret"),
        SecretBox::with_keys(keys, "mail-jobs"),
        SecretBox::with_keys(keys, headla_services::SECRET_PURPOSE_PROVIDER),
        SecretBox::with_keys(keys, headla_services::SECRET_PURPOSE_WEBHOOK),
    );
    move |kind, old| {
        let b = match kind {
            Sealed::SmtpPassword => &smtp,
            Sealed::TwoFactor => &totp,
            Sealed::Message => &jobs,
            Sealed::ProviderSecret => &provider,
            Sealed::WebhookSecret => &webhook,
        };
        b.reseal(old).map_err(|e| e.to_string())
    }
}

/// The activity entry of a rotation: which key is current, which are still accepted, and the version of the sealed format that seals now,
/// so a rotation that only changes the version can be told from one that changes nothing (the
/// transaction adds how many values it sealed again).
pub fn audit_of(keys: &Keyring) -> Audit {
    let mut audit = Audit::new(&Caller::system(None), "secret_rotated", "settings", "1");
    audit.after = Some(json!({
        "current_key": keys.current().id(),
        "previous_keys": keys.previous().iter().map(|k| k.id()).collect::<Vec<_>>(),
        "sealed_version": SecretBox::newest_version(),
    }));
    audit
}

/// What the command prints after a rotation: how much was sealed again, and what that means for the operator.
fn report(keys: &Keyring, done: &Resealed) -> String {
    let (key, version) = (keys.current().id(), SecretBox::newest_version());
    let meaning = if !keys.previous().is_empty() {
        "Everything is under the current key now. Remove HEADLA_SECRET_PREVIOUS (or the old lines of the keyring file) and restart.".into()
    } else if *done == Resealed::default() {
        format!("The keyring has no previous key, and everything was in version {version} already: nothing had to be sealed again.")
    } else {
        // With one key in the keyring, a value that was not current can only have had an older version.
        format!("The key is the same as before. These values were in an older version of the sealed format and are in version {version} now.")
    };
    format!(
        "Re-sealed under key {key} in version {version}: {} SMTP password, {} two-factor secrets, {} provider secrets, {} webhook keys, {} waiting messages.\n{meaning}",
        done.smtp_password, done.two_factor, done.provider_secrets, done.webhook_secrets, done.messages
    )
}

/// Run the rotation; the exit code of the command.
pub async fn rotate(cfg: &Config) -> i32 {
    let cfg = Config {
        demo: false,
        ..cfg.clone()
    };
    let started = match start(&cfg).await {
        Ok(s) => s,
        Err(e) => {
            warn(e);
            return 1;
        }
    };
    let keys = &started.keys;
    let queue = headla_core::queue_name(started.db.pg_schema.as_deref());
    let reseal = reseal_with(keys);
    let audit = audit_of(keys);
    match rotate_sealed(&started.db, &queue, &reseal, audit).await {
        Ok(done) => {
            say(report(keys, &done));
            0
        }
        Err(e) => {
            warn(e);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_names_key_ids_and_never_a_secret() {
        let keys = Keyring::new(
            b"0123456789abcdef0123456789abcdef",
            &[b"an older secret that was replaced"],
        );
        let audit = audit_of(&keys);
        let text = audit.after.map(|v| v.to_string()).unwrap_or_default();
        assert_eq!(audit.action, "secret_rotated");
        assert!(
            text.contains(keys.current().id()) && text.contains(keys.previous()[0].id()),
            "{text}"
        );
        assert!(
            !text.contains("0123456789abcdef") && !text.contains("older secret"),
            "{text}"
        );
        assert!(text.contains("\"sealed_version\":\"v2\""), "{text}");
    }

    /// Closest existing test: `a_rotation_that_changes_only_the_version_says_so` in `tests/rotate.rs`, which runs the command for the two
    /// cases without a previous key; each kind of value and the case with one are compared here without a database.
    #[test]
    fn the_report_says_what_the_rotation_changed() {
        let nothing = Resealed::default();
        let some = Resealed {
            smtp_password: 1,
            two_factor: 2,
            provider_secrets: 3,
            webhook_secrets: 4,
            messages: 5,
        };
        let one = Keyring::single(b"0123456789abcdef0123456789abcdef");
        let said = report(&one, &some);
        assert!(said.contains(one.current().id()), "{said}");
        assert!(said.contains("in version v2: 1 SMTP password, 2 two-factor secrets, 3 provider secrets, 4 webhook keys, 5 waiting messages.\n"), "{said}");
        assert!(said.contains("were in an older version"), "{said}");
        let only_webhooks = Resealed {
            webhook_secrets: 1,
            ..nothing
        };
        assert!(report(&one, &only_webhooks).contains("were in an older version"));
        assert!(report(&one, &nothing).contains("nothing had to be sealed again"));
        let two = Keyring::new(
            b"0123456789abcdef0123456789abcdef",
            &[b"an older secret that was replaced"],
        );
        for done in [nothing, some] {
            let said = report(&two, &done);
            assert!(said.contains("Remove HEADLA_SECRET_PREVIOUS"), "{said}");
            assert!(!said.contains("older version"), "{said}");
        }
    }
}
