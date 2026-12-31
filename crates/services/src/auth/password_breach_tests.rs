//! The optional breached-password check on the path of a password change, with a fake range
//! service (OWASP ASVS 5.0.0 V6.2.12): off by default and then nothing leaves the server, a
//! breached password refused with only a prefix sent, and a failing service never blocks.

use super::tests::{add_ann, caller, sys, why, FIFTEEN, OLD, TWELVE};
use crate::auth::breach::RangeSource;
use crate::testing::{services_with, Fakes};
use crate::Services;
use async_trait::async_trait;
use headla_core::*;
use std::sync::{Arc, Mutex};

/// A range service with a fixed body that remembers every prefix it was asked.
pub(crate) struct Pwned {
    pub(crate) body: Result<String, String>,
    pub(crate) asked: Mutex<Vec<String>>,
}

#[async_trait]
impl RangeSource for Pwned {
    async fn range(&self, prefix: &str) -> Result<String, String> {
        if let Ok(mut a) = self.asked.lock() {
            a.push(prefix.to_string());
        }
        self.body.clone()
    }
}

async fn with_pwned(body: Result<String, String>, on: bool) -> (Services, Fakes, Arc<Pwned>) {
    let source = Arc::new(Pwned {
        body,
        asked: Mutex::default(),
    });
    let (s, f) = services_with(Snapshot::default(), source.clone());
    add_ann(&f, false).await;
    if on {
        let on = SettingsPatch::from_json(&serde_json::json!({"check_breached_passwords": true}));
        assert!(s
            .settings
            .update(&on.unwrap_or_default(), &sys())
            .await
            .is_ok());
    }
    (s, f, source)
}

pub(crate) fn listing(password: &str) -> String {
    let full = crate::auth::breach::digest(password);
    format!(
        "0018A45C4D1DEF81644B54AB7F969B88D65:3\r\n{}:42\r\n",
        &full[5..]
    )
}

#[tokio::test]
async fn the_breach_check_is_off_by_default_and_then_nothing_leaves_the_server() {
    let (s, _f, source) = with_pwned(Ok(listing(FIFTEEN)), false).await;
    let me = caller(&s).await;
    let changed = s.auth.change_password(&me, OLD, FIFTEEN).await;
    crate::testing::assert_renewed(&changed);
    assert!(
        source.asked.lock().map(|a| a.is_empty()).unwrap_or(false),
        "no call"
    );
}

#[tokio::test]
async fn when_it_is_on_a_breached_password_is_refused_and_only_a_prefix_is_sent() {
    let (s, _f, source) = with_pwned(Ok(listing(FIFTEEN)), true).await;
    let me = caller(&s).await;
    let r = why(s.auth.change_password(&me, OLD, FIFTEEN).await);
    assert!(
        r.starts_with("password:") && r.contains("data breach"),
        "{r}"
    );
    let asked = source.asked.lock().map(|a| a.clone()).unwrap_or_default();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        asked[0].len(),
        5,
        "the first five characters of the digest only"
    );
    // A password that the other rules refuse does not cause a call.
    let _ = s.auth.change_password(&me, OLD, TWELVE).await;
    assert_eq!(source.asked.lock().map(|a| a.len()).unwrap_or(0), 1);
    // One that is not in the listing passes.
    let changed = s
        .auth
        .change_password(&me, OLD, "another fine passphrase")
        .await;
    crate::testing::assert_renewed(&changed);
}

#[tokio::test]
async fn when_the_service_fails_the_check_fails_open() {
    let (s, _f, source) = with_pwned(Err("connection refused".into()), true).await;
    let me = caller(&s).await;
    let changed = s.auth.change_password(&me, OLD, FIFTEEN).await;
    crate::testing::assert_renewed(&changed);
    assert_eq!(
        source.asked.lock().map(|a| a.len()).unwrap_or(0),
        1,
        "it was tried"
    );
}
