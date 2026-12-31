//! In-memory fake repositories for service unit tests (no database, no Redis).

mod administrators;
mod events;
mod hooks;
mod items;
pub mod logs;
mod mail;
mod people;
mod person_change;
mod providers;
mod readings;
mod revisions;
mod roles;
mod sessions;
mod snapshots;
mod start;
mod store;
mod system;
mod two_factor;

pub use events::next_event;
pub use hooks::FakeWebhooks;
pub use items::FakeItems;
pub use mail::{FakeDevices, FakeOneTime, FakeOutbox, FakeStore};
pub use people::FakeUsers;
pub use providers::{FakeFlows, FakeIdentities, FakeProviders};
pub use revisions::FakeRevisions;
pub use roles::{holds, member, FakeRoles};
pub use sessions::FakeSessions;
pub use snapshots::FakeSnapshots;
pub use start::calling;
pub use store::{FakeActivity, FakeSchema, FakeSettings};
pub use system::{FakeApiTokens, FakeJobs, FakeSetup};
pub use two_factor::FakeTwoFactor;

use crate::Services;
use headla_core::*;
use headla_db::Repositories;
use std::sync::{Arc, Mutex};

/// Every write a fake repository was asked to log.
pub type Log = Arc<Mutex<Vec<Audit>>>;

/// The value behind `m`, or an internal error when a test panicked while it held the lock.
fn locked<T>(m: &Mutex<T>) -> ApiResult<std::sync::MutexGuard<'_, T>> {
    m.lock().map_err(|e| ApiError::internal(e.to_string()))
}

/// Record a write in the log.
pub fn push(log: &Log, audit: Audit) {
    if let Ok(mut l) = log.lock() {
        l.push(audit);
    }
}

pub struct Fakes {
    pub snap: Arc<FakeSnapshots>,
    pub items: Arc<FakeItems>,
    pub revisions: Arc<FakeRevisions>,
    pub users: Arc<FakeUsers>,
    pub roles: Arc<FakeRoles>,
    pub schema: Arc<FakeSchema>,
    pub activity: Arc<FakeActivity>,
    pub api_tokens: Arc<FakeApiTokens>,
    pub setup: Arc<FakeSetup>,
    pub jobs: Arc<FakeJobs>,
    pub webhooks: Arc<FakeWebhooks>,
    pub one_time: Arc<FakeOneTime>,
    pub sessions: Arc<FakeSessions>,
    pub two_factor: Arc<FakeTwoFactor>,
    pub outbox: Arc<FakeOutbox>,
    pub identities: Arc<FakeIdentities>,
    pub log: Log,
}

/// A user as the fakes store it (the password hash is set by the test when needed).
pub fn user(id: &str, email: &str) -> User {
    User {
        id: id.into(),
        email: email.into(),
        first_name: String::new(),
        last_name: String::new(),
        password_hash: String::new(),
        status: "active".into(),
        ..Default::default()
    }
}

/// A role with the id `id`; a superuser is the built-in Administrator role, keyed as that role is (issue #508).
pub fn role(id: &str, superuser: bool) -> Role {
    Role {
        id: id.into(),
        key: superuser.then(|| ADMINISTRATOR_KEY.into()),
        name: id.into(),
        description: String::new(),
        is_superuser: superuser,
        require_two_factor: false,
        admin_access: true,
        based_on: None,
        ip_allow: vec![],
    }
}

/// A collection `name` with its key and `fields`.
pub fn collection(name: &str, fields: Vec<Field>) -> Collection {
    let mut all = vec![Field::primary_key()];
    all.extend(fields);
    Collection {
        collection: name.into(),
        fields: all,
        ..Default::default()
    }
}

/// The collection `articles` with its key only: what a patch of one of its fields is applied in.
pub fn articles() -> Collection {
    collection("articles", vec![])
}

/// The signed-in person "w" of the role `watcher`, on request "req-1" (the automation and job tests watch with it).
pub fn watcher() -> Caller {
    Caller {
        user: Some("w".into()),
        roles: vec!["watcher".into(), AUTHENTICATED_ROLE.into()],
        request: Some("req-1".into()),
        ..Caller::anon()
    }
}

pub fn grant(role: &str, coll: &str, privilege: &str, effect: &str) -> Grant {
    Grant::whole(role, coll, privilege, effect)
}

/// The repositories over the fakes (settings, devices, the outbox and the processed messages have
/// fakes of their own that no test reads back).
fn repositories(fakes: &Fakes) -> Repositories {
    Repositories {
        snapshots: fakes.snap.clone(),
        items: fakes.items.clone(),
        revisions: fakes.revisions.clone(),
        schema: fakes.schema.clone(),
        users: fakes.users.clone(),
        sessions: fakes.sessions.clone(),
        roles: fakes.roles.clone(),
        settings: Arc::new(FakeSettings::new(fakes.log.clone())),
        activity: fakes.activity.clone(),
        api_tokens: fakes.api_tokens.clone(),
        setup: fakes.setup.clone(),
        jobs: fakes.jobs.clone(),
        webhooks: fakes.webhooks.clone(),
        one_time: fakes.one_time.clone(),
        identities: fakes.identities.clone(),
        providers: Arc::new(FakeProviders::default()),
        flows: Arc::new(FakeFlows::default()),
        devices: Arc::new(FakeDevices::with_outbox(fakes.outbox.clone())),
        two_factor: fakes.two_factor.clone(),
        outbox: Arc::new(FakeStore::default()),
        processed: Arc::new(headla_jobs::MemoryProcessed::default()),
    }
}

/// Services over fakes with no model and `people` (id, email, status), each with the password `password` and no role.
pub async fn with_people(password: &str, people: &[(&str, &str, &str)]) -> (Services, Fakes) {
    let (s, f) = services(Snapshot::default());
    let hash = crate::auth::hash_password(password)
        .await
        .unwrap_or_default();
    for (id, email, status) in people {
        let mut u = user(id, email);
        u.password_hash = hash.clone();
        u.status = (*status).into();
        f.users.add(u, &[]);
    }
    (s, f)
}

/// A request from the address `ip`, as request "req-1", with no user agent.
pub fn from(ip: &str) -> crate::auth::Origin {
    crate::auth::Origin {
        ip: Some(ip.into()),
        request: Some("req-1".into()),
        user_agent: None,
    }
}

/// Services over fakes that start with `snap`; Redis points at a closed port.
pub fn services(snap: Snapshot) -> (Services, Fakes) {
    services_with(snap, Arc::new(crate::auth::breach::NoSource))
}

/// `email` signed in with `password` from `from`, as the caller of a request from the same address (sign-in must work).
pub async fn signed_in(
    s: &Services,
    email: &str,
    password: &str,
    from: crate::auth::Origin,
) -> Caller {
    let ip = from.ip.clone();
    let Ok(t) = s.auth.login(email, password, from).await else {
        panic!("sign-in failed")
    };
    s.auth
        .authenticate(Some(&t.access_token), ip)
        .await
        .unwrap_or_else(|_| Caller::anon())
}

/// The time of every service made by [`services`], in seconds: the middle of a 30-second step of the authenticator codes (the step starts at
/// 1_700_000_010), so no test depends on the wall clock or can be caught by the end of a step (issue #323).
pub const AT: u64 = 1_700_000_025;

/// [`services`] with a source for the breached-password check.
pub fn services_with(
    snap: Snapshot,
    breach: Arc<dyn crate::auth::breach::RangeSource>,
) -> (Services, Fakes) {
    let log: Log = Arc::default();
    let one_time = Arc::new(FakeOneTime::default());
    let outbox = Arc::new(FakeOutbox::default());
    let sessions = Arc::new(FakeSessions::default());
    let people = FakeUsers::new(log.clone()).with_attachments(one_time.clone(), outbox.clone());
    let people = Arc::new(people.with_sessions(sessions.clone()));
    let snap = Arc::new(FakeSnapshots::new(snap));
    let revisions = Arc::new(FakeRevisions::default());
    let fakes = Fakes {
        snap: snap.clone(),
        items: Arc::new(FakeItems::new(log.clone(), revisions.clone())),
        revisions,
        users: people.clone(),
        two_factor: Arc::new(FakeTwoFactor::on(people)),
        roles: Arc::new(FakeRoles::new(log.clone(), snap)),
        schema: Arc::new(FakeSchema::new(log.clone())),
        activity: Arc::new(FakeActivity::default()),
        api_tokens: Arc::new(FakeApiTokens::new(log.clone())),
        setup: Arc::new(FakeSetup::new(log.clone())),
        jobs: Arc::new(FakeJobs::new(log.clone())),
        webhooks: Arc::new(FakeWebhooks::new(log.clone())),
        one_time,
        sessions,
        identities: Arc::new(FakeIdentities::with_outbox(outbox.clone(), log.clone())),
        outbox,
        log: log.clone(),
    };
    let hosts = headla_core::net::hosts::OutboundHosts::Every;
    (start::started(&fakes, breach, hosts), fakes)
}

/// The actions logged so far, as `action collection item`.
pub fn actions(log: &Log) -> Vec<String> {
    let entry = |a: &Audit| {
        let item = a.item.as_deref().unwrap_or("?");
        format!("{} {} {item}", a.action, a.collection)
    };
    log.lock()
        .map(|l| l.iter().map(entry).collect())
        .unwrap_or_default()
}

/// Issue #752: person `id` is removed, then `call` must be refused as locked (429) without reading any person. A refused
/// request that read the person first would answer 403 for the removed person, or count a read.
pub async fn refused_unread<T: std::fmt::Debug>(
    fakes: &Fakes,
    id: &str,
    call: impl std::future::Future<Output = ApiResult<T>>,
) {
    if let Ok(mut users) = fakes.users.users.lock() {
        users.retain(|u| u.id != id);
    }
    let gets = &fakes.users.gets;
    gets.store(0, std::sync::atomic::Ordering::SeqCst);
    let r = call.await;
    assert!(matches!(r, Err(ApiError::TooManyAttempts(_))), "{r:?}");
    let reads = gets.load(std::sync::atomic::Ordering::SeqCst);
    assert_eq!(reads, 0, "people read while locked");
}

/// A saved password change (or other saved change of the caller) renewed the caller's session: not only no error, but new
/// tokens, not `Ended` (#786).
pub fn assert_renewed(changed: &ApiResult<crate::auth::SessionAfterSave>) {
    let renewed = matches!(changed, Ok(crate::auth::SessionAfterSave::Renewed(_)));
    assert!(renewed, "renewed: {changed:?}");
}

/// The last message with this template says its moment in Yangon's clock, with the offset and the name of the zone (#1001).
pub fn assert_says_when_in_yangon(fakes: &Fakes, template: &str) {
    let when = fakes.outbox.last_var(template, "when").unwrap_or_default();
    let named = when.ends_with(" UTC+06:30 (Asia/Yangon)");
    assert!(named, "{template}: {when}");
}
