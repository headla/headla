//! What an administrator sets for each provider (issue #127): turn it on, give its client id and secret (the secret is write only: the
//! API says only whether one is saved, and it is sealed with the keyring), the address of an OpenID provider, and the rule of sign-up
//! (whether, with which role, from which email domains) and whether the provider's own multi-factor sign-in counts. Reading
//! needs `update` on `headla:settings` without a column list, and saving an administrator (issue #1850): a provider decides who signs in. Turning a provider on is refused until it can work, and sign-up never gives the role of a superuser.

use super::settings::{check_client_id, check_client_secret, check_hosts, check_issuer};
use super::{Kind, Preset};
use crate::auth::methods::AuthMethod;
use crate::auth::AuthService;
use crate::shared::administrator::require_administrator;
use crate::shared::crud::CrudService;
use headla_core::items::told;
use headla_core::*;
use headla_db::ProviderRow;

/// A provider as an administrator sees it. The secret is never part of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderView {
    pub id: String,
    pub label: String,
    pub kind: &'static str,
    pub enabled: bool,
    pub client_id: String,
    pub secret_saved: bool,
    pub issuer: String,
    /// The address the provider has when none is set (empty: one must be given).
    pub default_issuer: String,
    pub signup_enabled: bool,
    pub signup_role: String,
    pub allowed_domains: Vec<String>,
    pub trust_mfa: bool,
    /// The address to give the provider as the redirect address.
    pub redirect_uri: String,
}

/// What changes; what is left out stays. The secret is written, never read.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ProviderChange {
    pub enabled: Option<bool>,
    pub client_id: Option<String>,
    /// A new secret; an empty text takes the saved one away.
    pub client_secret: Option<String>,
    pub issuer: Option<String>,
    pub signup_enabled: Option<bool>,
    pub signup_role: Option<String>,
    pub allowed_domains: Option<Vec<String>>,
    pub trust_mfa: Option<bool>,
}

impl std::fmt::Debug for ProviderChange {
    /// The secret is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderChange")
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

/// The domains as they are kept: lower case, trimmed, each one a plain domain name, no duplicates.
pub fn clean_domains(list: &[String]) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = vec![];
    for d in list {
        let d = d.trim().trim_start_matches('@').to_lowercase();
        let plain = !d.is_empty()
            && d.len() <= 253
            && d.contains('.')
            && d.split('.')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        if !plain {
            return Err(format!("\"{}\" is not a domain name.", told(&d)));
        }
        if !out.contains(&d) {
            out.push(d);
        }
    }
    Ok(out)
}

impl AuthService {
    /// The methods that are providers of the redirect flow, with their presets.
    fn provider_kinds(&self) -> Vec<(&'static dyn AuthMethod, Preset)> {
        crate::auth::methods::shared()
            .all()
            .iter()
            .filter_map(|m| m.preset().map(|p| (*m, p)))
            .collect()
    }

    fn view(&self, m: &dyn AuthMethod, preset: &Preset, row: Option<&ProviderRow>) -> ProviderView {
        let row = row.cloned().unwrap_or_else(|| ProviderRow {
            id: m.id().into(),
            ..ProviderRow::default()
        });
        ProviderView {
            id: m.id().to_string(),
            label: m.meta().label.to_string(),
            kind: if preset.kind == Kind::GitHub {
                "oauth"
            } else {
                "oidc"
            },
            enabled: row.enabled,
            client_id: row.client_id,
            secret_saved: row.client_secret_enc.is_some(),
            issuer: row.issuer,
            default_issuer: preset.issuer.to_string(),
            signup_enabled: row.signup_enabled,
            signup_role: row.signup_role,
            allowed_domains: row.allowed_domains,
            trust_mfa: row.trust_mfa,
            redirect_uri: self.providers.redirect_uri(m.id()),
        }
    }

    /// Every provider, with what is set for it (needs the whole `update` grant on `headla:settings`).
    pub async fn provider_settings(&self, acc: &Caller) -> ApiResult<Vec<ProviderView>> {
        self.require_whole(acc, "headla:settings", "update").await?;
        let rows = self.providers.rows.all().await?;
        Ok(self
            .provider_kinds()
            .iter()
            .map(|(m, p)| self.view(*m, p, rows.iter().find(|r| r.id == m.id())))
            .collect())
    }

    /// Change what is set for a provider (an administrator only).
    pub async fn save_provider(
        &self,
        acc: &Caller,
        id: &str,
        change: &ProviderChange,
    ) -> ApiResult<ProviderView> {
        self.require_whole(acc, "headla:settings", "update").await?;
        require_administrator(acc, "the sign-in providers")?;
        let kinds = self.provider_kinds();
        let Some((method, preset)) = kinds.iter().find(|(m, _)| m.id() == id) else {
            return Err(ApiError::not_found(format!(
                "There is no sign-in provider \"{id}\".",
                id = told(id)
            )));
        };
        let before = self.providers.rows.get(id).await?;
        let mut row = before.clone().unwrap_or_else(|| ProviderRow {
            id: id.into(),
            ..ProviderRow::default()
        });
        self.apply(&mut row, change).await?;
        let mut errors = vec![];
        if row.enabled {
            if row.client_id.trim().is_empty() {
                errors.push(FieldError::new(
                    "client_id",
                    "Give the client id before turning the provider on.",
                ));
            }
            if row.client_secret_enc.is_none() {
                errors.push(FieldError::new(
                    "client_secret",
                    "Give the client secret before turning the provider on.",
                ));
            }
            if row.issuer.trim().is_empty() && preset.issuer.is_empty() {
                errors.push(FieldError::new(
                    "issuer",
                    "Give the address of the provider before turning it on.",
                ));
            }
            if row.signup_enabled && row.signup_role.is_empty() {
                errors.push(FieldError::new(
                    "signup_role",
                    "Choose the role a new account gets.",
                ));
            }
        }
        if !errors.is_empty() {
            return Err(ApiError::Invalid(errors));
        }
        check_hosts(&self.ctx.hosts, preset, (before.as_ref(), &row))?;
        let mut audit = Audit::new(acc, "update", "settings", id);
        audit.before = before
            .map(|b| serde_json::json!({"enabled": b.enabled, "signup_enabled": b.signup_enabled}));
        audit.after = Some(
            serde_json::json!({"provider": id, "enabled": row.enabled, "signup_enabled": row.signup_enabled}),
        );
        self.providers.rows.save(&row, audit).await?;
        self.written().await;
        Ok(self.view(*method, preset, Some(&row)))
    }

    /// Apply a change to a row, checking each value.
    async fn apply(&self, row: &mut ProviderRow, c: &ProviderChange) -> ApiResult<()> {
        if let Some(on) = c.enabled {
            row.enabled = on;
        }
        if let Some(id) = &c.client_id {
            row.client_id = check_client_id(id)?;
        }
        if let Some(secret) = &c.client_secret {
            check_client_secret(secret)?;
            row.client_secret_enc = if secret.is_empty() {
                None
            } else {
                Some(
                    self.providers
                        .sealed
                        .seal(secret)
                        .map_err(|e| ApiError::internal(e.to_string()))?,
                )
            };
        }
        if let Some(issuer) = &c.issuer {
            let issuer = issuer.trim().trim_end_matches('/');
            if !issuer.is_empty() {
                check_issuer(issuer)?;
            }
            row.issuer = issuer.to_string();
        }
        self.apply_signup(row, c).await?;
        if let Some(on) = c.trust_mfa {
            row.trust_mfa = on;
        }
        Ok(())
    }
    /// Apply the sign-up part of a change: whether, with which role (never a superuser's), from which domains.
    async fn apply_signup(&self, row: &mut ProviderRow, c: &ProviderChange) -> ApiResult<()> {
        let bad = |field: &str, message: &str| ApiError::field(field, message);
        if let Some(on) = c.signup_enabled {
            row.signup_enabled = on;
        }
        if let Some(role) = &c.signup_role {
            row.signup_role.clear();
            if !role.is_empty() {
                let snapshot = self.ctx.snapshots.load().await?;
                match snapshot.role(role) {
                    None => return Err(bad("signup_role", "There is no such role.")),
                    Some(r) if r.is_superuser => {
                        return Err(bad(
                            "signup_role",
                            "A person who signs up never gets a superuser role.",
                        ))
                    }
                    Some(_) => {}
                }
                row.signup_role = snapshot.role_id(role).unwrap_or_else(|| role.clone());
            }
        }
        if let Some(list) = &c.allowed_domains {
            row.allowed_domains = clean_domains(list).map_err(|m| bad("allowed_domains", &m))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains_are_kept_plain_lower_case_and_once() {
        let list = vec![
            " Example.COM ".to_string(),
            "@corp.test".to_string(),
            "example.com".to_string(),
        ];
        assert_eq!(
            clean_domains(&list),
            Ok(vec!["example.com".to_string(), "corp.test".to_string()])
        );
        assert!(clean_domains(&["no-dot".to_string()]).is_err());
        assert!(clean_domains(&["a b.com".to_string()]).is_err());
        assert!(clean_domains(&["x..com".to_string()]).is_err());
        assert!(clean_domains(&["*.com".to_string()]).is_err());
        assert_eq!(clean_domains(&[]), Ok(vec![]));
    }
}
