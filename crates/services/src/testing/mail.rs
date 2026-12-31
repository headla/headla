//! Fake one-time link, device and outbox implementations.

use super::locked;
use async_trait::async_trait;
use headla_core::*;
use headla_core::{OutboxEvent, OutboxStore};
use headla_db::{Consumed, DeviceRepository, DeviceSeen, OneTimeRepository, Purpose};
use headla_mail::{Outbox, OutgoingMail};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// One stored link: digest, person, purpose, whether it expired and whether it was used.
struct Link {
    hash: String,
    user: String,
    purpose: Purpose,
    payload: String,
    expired: bool,
    used: bool,
}

/// Links with the rules of the database: single use, expiry, replacement.
#[derive(Default)]
pub struct FakeOneTime {
    links: Mutex<Vec<Link>>,
}

impl FakeOneTime {
    /// Store a link that was attached to a change (what the database does in the change's own
    /// transaction), with the same replacement rule as `issue_with`.
    pub fn store(&self, link: &NewLink) {
        let Some(purpose) = Purpose::parse(&link.purpose) else {
            return;
        };
        if let Ok(mut all) = self.links.lock() {
            for l in all
                .iter_mut()
                .filter(|l| l.user == link.user_id && l.purpose == purpose)
            {
                l.used = true;
            }
            all.push(Link {
                hash: link.token_hash.clone(),
                user: link.user_id.clone(),
                purpose,
                payload: link.payload.clone(),
                expired: false,
                used: false,
            });
        }
    }

    /// Stop the open links with which the person `user` could set a password (as the database does with their new password or address).
    pub fn end_password_links(&self, user: &str) {
        let ends =
            |l: &Link| l.user == user && [Purpose::Invite, Purpose::Reset].contains(&l.purpose);
        if let Ok(mut all) = self.links.lock() {
            all.iter_mut().for_each(|l| l.used |= ends(l));
        }
    }

    /// The digests stored so far.
    pub fn hashes(&self) -> Vec<String> {
        self.links
            .lock()
            .map(|l| l.iter().map(|x| x.hash.clone()).collect())
            .unwrap_or_default()
    }

    /// Let every link expire (the clock moved on).
    pub fn expire_all(&self) {
        if let Ok(mut all) = self.links.lock() {
            all.iter_mut().for_each(|l| l.expired = true);
        }
    }
}

#[async_trait]
impl OneTimeRepository for FakeOneTime {
    async fn issue_with(
        &self,
        (token_hash, user_id, purpose): (&str, &str, Purpose),
        ttl_secs: u64,
        payload: &str,
    ) -> ApiResult<()> {
        self.store(&NewLink {
            token_hash: token_hash.into(),
            user_id: user_id.into(),
            purpose: purpose.as_str().into(),
            ttl_secs,
            payload: payload.into(),
        });
        Ok(())
    }

    async fn peek(&self, token_hash: &str) -> ApiResult<Option<Consumed>> {
        let all = locked(&self.links)?;
        Ok(all
            .iter()
            .find(|l| l.hash == token_hash && !l.used && !l.expired)
            .map(|l| Consumed {
                user_id: l.user.clone(),
                purpose: l.purpose,
                payload: l.payload.clone(),
            }))
    }

    async fn consume_full(&self, token_hash: &str) -> ApiResult<Option<Consumed>> {
        let mut all = locked(&self.links)?;
        let found = all
            .iter_mut()
            .find(|l| l.hash == token_hash && !l.used && !l.expired);
        Ok(found.map(|l| {
            l.used = true;
            Consumed {
                user_id: l.user.clone(),
                purpose: l.purpose,
                payload: l.payload.clone(),
            }
        }))
    }
}

/// Devices by (person, fingerprint).
#[derive(Default)]
pub struct FakeDevices {
    seen: Mutex<Vec<(String, String)>>,
    /// Where the notice of a new device goes once the device is recorded.
    outbox: Option<std::sync::Arc<FakeOutbox>>,
}

impl FakeDevices {
    /// Devices whose notices are delivered to `outbox`.
    pub fn with_outbox(outbox: std::sync::Arc<FakeOutbox>) -> FakeDevices {
        FakeDevices {
            seen: Mutex::default(),
            outbox: Some(outbox),
        }
    }
}

#[async_trait]
impl DeviceRepository for FakeDevices {
    async fn seen(
        &self,
        user_id: &str,
        fingerprint: &str,
        _agent: &str,
        notice: &Attachments,
    ) -> ApiResult<DeviceSeen> {
        let mut all = locked(&self.seen)?;
        let key = (user_id.to_string(), fingerprint.to_string());
        if all.contains(&key) {
            return Ok(DeviceSeen::Known);
        }
        let first = !all.iter().any(|(u, _)| u == user_id);
        all.push(key);
        if first {
            return Ok(DeviceSeen::First);
        }
        // Like the database: the notice goes with the device row, only for a new device.
        if let Some(outbox) = &self.outbox {
            outbox.deliver(notice);
        }
        Ok(DeviceSeen::New)
    }
}

/// An outbox that keeps what was queued; `ready` can be switched off.
pub struct FakeOutbox {
    pub sent: Mutex<Vec<OutgoingMail>>,
    ready: AtomicBool,
}

impl Default for FakeOutbox {
    fn default() -> FakeOutbox {
        FakeOutbox {
            sent: Mutex::default(),
            ready: AtomicBool::new(true),
        }
    }
}

/// The name of the pending job a fake message is attached as.
const FAKE_MAIL: &str = "fake.mail";

impl FakeOutbox {
    /// The change `audit` was committed: queue the messages that went with it.
    pub fn committed(&self, audit: &Audit) {
        self.deliver(&audit.attach);
    }

    /// What was committed carried `attach`: queue its messages.
    pub fn deliver(&self, attach: &Attachments) {
        for job in attach.jobs.iter().filter(|j| j.name == FAKE_MAIL) {
            if let (Ok(mail), Ok(mut sent)) = (
                serde_json::from_value(job.payload.clone()),
                self.sent.lock(),
            ) {
                sent.push(mail);
            }
        }
    }

    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::SeqCst);
    }

    /// The (to, template) of everything queued, in order.
    pub fn queued(&self) -> Vec<(String, String)> {
        self.sent
            .lock()
            .map(|s| {
                s.iter()
                    .map(|m| (m.to.clone(), m.template.clone()))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The first message queued (a test that expects one).
    pub fn first(&self) -> OutgoingMail {
        let sent = self.sent.lock().map(|m| m.first().cloned());
        sent.ok()
            .flatten()
            .unwrap_or_else(|| panic!("no message was queued"))
    }

    /// The variable `name` of the last message with this template.
    pub fn last_var(&self, template: &str, name: &str) -> Option<String> {
        let all = self.sent.lock().ok()?;
        let mail = all.iter().rev().find(|m| m.template == template)?;
        mail.vars.get(name).cloned()
    }

    /// The link variable of the last message with this template.
    pub fn last_link(&self, template: &str) -> Option<String> {
        self.last_var(template, "link")
    }
}

#[async_trait]
impl Outbox for FakeOutbox {
    fn attach(&self, audit: &mut Audit, mail: OutgoingMail) -> ApiResult<()> {
        // Like the database: the message goes with the change and only exists once it commits.
        let payload = serde_json::to_value(&mail).map_err(|e| ApiError::internal(e.to_string()))?;
        audit.queue(PendingJob {
            id: format!("fake-{}", locked(&self.sent)?.len()),
            name: FAKE_MAIL.into(),
            version: 1,
            payload,
            max_attempts: 1,
        });
        Ok(())
    }

    async fn queue(&self, mail: OutgoingMail) -> ApiResult<()> {
        locked(&self.sent)?.push(mail);
        Ok(())
    }

    async fn ready(&self) -> bool {
        self.ready.load(Ordering::SeqCst)
    }
}

/// An outbox store that only keeps what was added (the services never read it back).
#[derive(Default)]
pub struct FakeStore {
    pub jobs: Mutex<Vec<PendingJob>>,
}

#[async_trait]
impl OutboxStore for FakeStore {
    async fn add(&self, jobs: Vec<PendingJob>) -> ApiResult<()> {
        locked(&self.jobs)?.extend(jobs);
        Ok(())
    }

    async fn forward(&self, _batch: usize) -> ApiResult<usize> {
        Ok(0)
    }

    async fn claim_events(
        &self,
        _batch: usize,
        _lease: std::time::Duration,
    ) -> ApiResult<Vec<OutboxEvent>> {
        Ok(vec![])
    }

    async fn finish_event(&self, _id: &str, _jobs: Vec<PendingJob>) -> ApiResult<()> {
        Ok(())
    }

    async fn pending(&self) -> ApiResult<u64> {
        Ok(locked(&self.jobs)?.len() as u64)
    }
}
