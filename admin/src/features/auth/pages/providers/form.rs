//! What an administrator types for a provider and what changed from what is saved (issue #127). The client secret is write-only: left
//! empty it stays as it is; the server never sends it back.

use headla_wire::providers::{ProviderChange, ProviderSettings};

/// The boxes of one provider's card.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Form {
    pub enabled: bool,
    pub client_id: String,
    pub secret: String,
    pub issuer: String,
    pub signup: bool,
    pub role: String,
    pub domains: Vec<String>,
    pub trust_mfa: bool,
}

impl Form {
    /// The boxes as the server has them now (the secret box is empty).
    pub fn of(p: &ProviderSettings) -> Form {
        Form {
            enabled: p.enabled,
            client_id: p.client_id.clone(),
            secret: String::new(),
            issuer: p.issuer.clone(),
            signup: p.signup_enabled,
            role: p.signup_role.clone(),
            domains: p.allowed_domains.clone(),
            trust_mfa: p.trust_mfa,
        }
    }
}

/// Only what differs from what is saved; empty when nothing does.
pub fn changes(saved: &ProviderSettings, f: &Form) -> ProviderChange {
    let text = |now: &str, new: &str| (now != new.trim()).then(|| new.trim().to_string());
    ProviderChange {
        enabled: (saved.enabled != f.enabled).then_some(f.enabled),
        client_id: text(&saved.client_id, &f.client_id),
        client_secret: Some(f.secret.clone()).filter(|s| !s.is_empty()),
        issuer: text(&saved.issuer, &f.issuer),
        signup_enabled: (saved.signup_enabled != f.signup).then_some(f.signup),
        signup_role: text(&saved.signup_role, &f.role),
        allowed_domains: (saved.allowed_domains != f.domains).then(|| f.domains.clone()),
        trust_mfa: (saved.trust_mfa != f.trust_mfa).then_some(f.trust_mfa),
    }
}

/// Does the change say nothing?
pub fn is_empty(c: &ProviderChange) -> bool {
    *c == ProviderChange::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved() -> ProviderSettings {
        ProviderSettings {
            id: "google".into(),
            client_id: "abc".into(),
            secret_saved: true,
            allowed_domains: vec!["a.example".into()],
            ..ProviderSettings::default()
        }
    }

    #[test]
    fn nothing_typed_is_nothing_to_save_and_the_secret_box_starts_empty() {
        let f = Form::of(&saved());
        assert_eq!(f.secret, "");
        assert!(is_empty(&changes(&saved(), &f)));
    }

    #[test]
    fn only_what_differs_is_sent_and_a_secret_only_when_typed() {
        let mut f = Form::of(&saved());
        f.enabled = true;
        f.client_id = " xyz ".into();
        f.secret = "new-secret".into();
        f.domains.push("b.example".into());
        let c = changes(&saved(), &f);
        assert_eq!(c.enabled, Some(true));
        assert_eq!(c.client_id.as_deref(), Some("xyz"));
        assert_eq!(c.client_secret.as_deref(), Some("new-secret"));
        assert_eq!(c.allowed_domains.as_ref().map(Vec::len), Some(2));
        assert_eq!(
            (c.issuer, c.signup_enabled, c.trust_mfa),
            (None, None, None)
        );
    }
}
