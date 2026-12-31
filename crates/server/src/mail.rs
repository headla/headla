//! The mailer of a running server: its mode, template folder and a way to read the
//! saved email settings from the database.

use crate::Config;
use headla_core::net::hosts::OutboundHosts;
use headla_core::transport::Allowed;
use headla_db::Repositories;
use headla_mail::Mailer;
use headla_secrets::Keyring;
use std::sync::Arc;

/// The mailer of `cfg`, which sends to a mail server among `hosts` only.
pub fn mailer(
    cfg: &Config,
    keys: &Keyring,
    repos: &Repositories,
    hosts: &OutboundHosts,
) -> Arc<Mailer> {
    let source = headla_services::mail_settings_source(repos.settings.clone());
    Arc::new(
        Mailer::new(
            cfg.mail.clone(),
            keys.current().secret(),
            cfg.mail_templates.clone(),
            source,
        )
        // Messages and the SMTP password sealed with a previous key still open.
        .keyed(keys)
        .allow_plaintext(Allowed::parse(&cfg.allow_plaintext))
        .outbound_hosts(hosts.clone())
        // Sent messages are recorded in the database: a job that runs again sends nothing twice.
        .with_processed(repos.processed.clone()),
    )
}
