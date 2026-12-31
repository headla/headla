//! The optional TLS listener (`HEADLA_TLS_CERT` and `HEADLA_TLS_KEY`, PEM files): Headla ends TLS
//! itself with rustls (the aws-lc-rs provider used for PostgreSQL, Redis, SMTP and outgoing HTTPS too; no OpenSSL).
//!
//! * **Key exchange:** the hybrid post-quantum group X25519MLKEM768 first, then the classical groups for a client
//!   that does not offer it (issue #951; NIST IR 8547).
//!
//! * **Protocols:** TLS 1.3 and TLS 1.2 only, 1.3 preferred (OWASP ASVS 5.0.0 V12.1.1; RFC 8446;
//!   RFC 9325 section 3.1.1). rustls has no older version, no compression and no renegotiation.
//! * **Cipher suites:** rustls's defaults: the three TLS 1.3 AEAD suites, and for TLS 1.2 only
//!   ECDHE with AES-GCM or ChaCha20-Poly1305, so every suite is forward secret and none is CBC
//!   (ASVS V12.1.2; RFC 9325 section 4.2). 0-RTT early data is off (RFC 8446 section 8).
//! * **Reload:** `SIGHUP` reads the two files again; a pair that cannot be read or does not match
//!   is logged and the running certificate stays. New connections get the new certificate, the
//!   open ones are not cut.
//! * **A slow client** cannot hold the listener: each handshake runs in its own task with a time
//!   limit and a cap on how many run at once.

mod listener;

pub use listener::TlsListener;

use rustls::crypto::aws_lc_rs::default_provider;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{version, ServerConfig};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tokio_rustls::TlsAcceptor;

/// The certificate and key of the server, and the settings built from them.
pub struct Tls {
    cert: PathBuf,
    key: PathBuf,
    current: RwLock<Arc<ServerConfig>>,
}

impl std::fmt::Debug for Tls {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tls").finish_non_exhaustive()
    }
}

/// Install aws-lc-rs as the process's crypto provider, once at start: the clients that take the process's provider
/// (Redis, outgoing HTTPS) then offer X25519MLKEM768 first too. A provider installed already is kept.
pub fn install_provider() {
    let _ = default_provider().install_default();
}

/// The rustls settings for a certificate chain and its key: TLS 1.3 and 1.2, X25519MLKEM768 first, HTTP/1.1.
pub fn server_config(cert: &Path, key: &Path) -> Result<ServerConfig, String> {
    let chain = CertificateDer::pem_file_iter(cert)
        .map_err(|e| format!("HEADLA_TLS_CERT {}: {e}", cert.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("HEADLA_TLS_CERT {}: {e}", cert.display()))?;
    if chain.is_empty() {
        return Err(format!(
            "HEADLA_TLS_CERT {} holds no certificate (it must be a PEM file)",
            cert.display()
        ));
    }
    let key = PrivateKeyDer::from_pem_file(key)
        .map_err(|e| format!("HEADLA_TLS_KEY {}: {e}", key.display()))?;
    let mut config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_protocol_versions(&[&version::TLS13, &version::TLS12])
        .map_err(|e| format!("TLS settings: {e}"))?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .map_err(|e| format!("the certificate and the key do not fit together: {e}"))?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(config)
}

impl Tls {
    /// Read the files; an error that names the file when one cannot be used.
    pub fn load(cert: &Path, key: &Path) -> Result<Arc<Tls>, String> {
        let config = server_config(cert, key)?;
        Ok(Arc::new(Tls {
            cert: cert.to_path_buf(),
            key: key.to_path_buf(),
            current: RwLock::new(Arc::new(config)),
        }))
    }

    /// Read the files again. On an error the certificate in use stays.
    pub fn reload(&self) -> Result<(), String> {
        let config = server_config(&self.cert, &self.key)?;
        let mut current = self.current.write().map_err(|e| e.to_string())?;
        *current = Arc::new(config);
        Ok(())
    }

    fn acceptor(&self) -> Option<TlsAcceptor> {
        self.current
            .read()
            .ok()
            .map(|c| TlsAcceptor::from(c.clone()))
    }
}

/// Read the certificate again on every `SIGHUP`, until the process ends.
#[cfg(unix)]
pub fn reload_on_hangup(tls: Arc<Tls>) {
    use tokio::signal::unix::{signal, SignalKind};
    let Ok(mut hangup) = signal(SignalKind::hangup()) else {
        tracing::warn!("could not listen for SIGHUP; the certificate is not reloaded");
        return;
    };
    tokio::spawn(async move {
        while hangup.recv().await.is_some() {
            match tls.reload() {
                Ok(()) => tracing::warn!("SIGHUP: the TLS certificate and key were read again"),
                Err(why) => tracing::error!(%why, "SIGHUP: keeping the TLS certificate in use"),
            }
        }
    });
}

#[cfg(not(unix))]
pub fn reload_on_hangup(_tls: Arc<Tls>) {}

#[cfg(test)]
#[path = "../tests/common/tls_pair.rs"]
mod tls_pair;

#[cfg(test)]
mod tests {
    use super::tls_pair::pair;
    use super::*;

    #[test]
    fn a_certificate_and_its_key_make_settings_for_tls_13_and_12_only() {
        let (cert, key, _) = pair("ok");
        let config = server_config(&cert, &key).unwrap();
        assert_eq!(config.alpn_protocols, vec![b"http/1.1".to_vec()]);
        assert_eq!(config.max_early_data_size, 0, "no 0-RTT");
        let groups: Vec<_> = config
            .crypto_provider()
            .kx_groups
            .iter()
            .map(|g| g.name())
            .collect();
        assert_eq!(
            groups.first(),
            Some(&rustls::NamedGroup::X25519MLKEM768),
            "post-quantum key exchange first, then the classical groups: {groups:?}"
        );
        assert!(groups.contains(&rustls::NamedGroup::X25519), "{groups:?}");
        install_provider();
        let process = rustls::crypto::CryptoProvider::get_default().unwrap();
        assert_eq!(
            process.kx_groups[0].name(),
            rustls::NamedGroup::X25519MLKEM768
        );
        assert!(Tls::load(&cert, &key).is_ok());
    }

    #[test]
    fn every_cipher_suite_is_authenticated_encryption_and_forward_secret() {
        let (cert, key, _) = pair("suites");
        let config = server_config(&cert, &key).unwrap();
        let suites = &config.crypto_provider().cipher_suites;
        assert!(suites.len() >= 5, "TLS 1.3 and 1.2 suites");
        for suite in suites {
            let name = format!("{:?}", suite.suite());
            let aead = name.contains("GCM") || name.contains("CHACHA20_POLY1305");
            assert!(
                aead,
                "{name} is not AES-GCM or ChaCha20-Poly1305 (RFC 9325 section 4.2)"
            );
            let tls13 = name.starts_with("TLS13_");
            assert!(
                tls13 || name.contains("ECDHE"),
                "{name} has no forward secrecy"
            );
            assert!(
                !name.contains("CBC") && !name.contains("RC4") && !name.contains("3DES"),
                "{name}"
            );
        }
    }

    #[test]
    fn a_missing_file_a_wrong_file_and_a_key_that_does_not_fit_are_told_by_name() {
        let (cert, key, _) = pair("bad");
        let (_, other_key, _) = pair("other");
        let missing = server_config(Path::new("/no/such/cert.pem"), &key).unwrap_err();
        assert!(
            missing.contains("HEADLA_TLS_CERT") && missing.contains("/no/such/cert.pem"),
            "{missing}"
        );
        let no_key = server_config(&cert, Path::new("/no/such/key.pem")).unwrap_err();
        assert!(no_key.contains("HEADLA_TLS_KEY"), "{no_key}");
        let not_pem = server_config(&key, &key).unwrap_err();
        assert!(not_pem.contains("HEADLA_TLS_CERT"), "{not_pem}");
        let mismatch = server_config(&cert, &other_key).unwrap_err();
        assert!(mismatch.contains("do not fit"), "{mismatch}");
    }

    #[test]
    fn a_reload_takes_a_new_pair_and_a_broken_one_keeps_the_old() {
        let (cert, key, _) = pair("reload");
        let tls = Tls::load(&cert, &key).unwrap();
        let before = tls.current.read().map(|c| Arc::as_ptr(&c.clone())).unwrap();
        let (new_cert, new_key, _) = pair("reload2");
        std::fs::copy(&new_cert, &cert).unwrap();
        std::fs::copy(&new_key, &key).unwrap();
        tls.reload().unwrap();
        let after = tls.current.read().map(|c| Arc::as_ptr(&c.clone())).unwrap();
        assert_ne!(before, after, "new settings");
        std::fs::write(&cert, "not a certificate").unwrap();
        assert!(tls.reload().is_err());
        let kept = tls.current.read().map(|c| Arc::as_ptr(&c.clone())).unwrap();
        assert_eq!(after, kept, "the old pair stays");
    }
}
