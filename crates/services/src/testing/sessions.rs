//! A fake session repository with a clock tests can move.

use super::people::{locked, Held, People};
use super::person_change::as_checked;
use async_trait::async_trait;
use headla_core::*;
use headla_db::{
    Attempt, Checked, Holder, NewSession, Race, Renew, Renewed, Rotated, SessionRepository, Spent,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

mod renewal;

/// Sessions by refresh token digest, with a clock tests can move forward to see the idle and
/// absolute timeouts work.
#[derive(Default)]
pub struct FakeSessions {
    pub sessions: Mutex<HashMap<String, Session>>,
    /// The roles people hold, shared with the fake users.
    pub roles: Held,
    /// The people, shared with the fake users: a renewal compares their token version with the session's.
    pub people: People,
    /// Per session id: (absolute end, last activity, refresh expiry), in seconds on the fake clock.
    stamps: Mutex<HashMap<String, (f64, f64, f64)>>,
    /// Seconds the fake clock is ahead of the real one.
    offset: Mutex<i64>,
    /// Refresh tokens a renewal replaced: digest to (session id, end of the grace).
    previous: Mutex<HashMap<String, (String, f64)>>,
    /// When set, removing sessions (by refresh token, one, or all or the other ones of a person) fails as a database error would.
    pub fail_delete: AtomicBool,
    /// When set, a rotation finds no session, as when the row went between the save and the renewal (#748).
    pub fail_rotate: AtomicBool,
    /// Tokens no session holds any more, as `headla_sessions_spend` keeps them in the database (#853); the fake never forgets them.
    spent: Mutex<HashMap<String, Spent>>,
    /// When set, reading the spent tokens fails as a database error would (#853).
    pub fail_spent: AtomicBool,
    /// How many times the race grace was tried (`take_replaced`), to show a guess does not try it (#853).
    pub take_replaced_calls: AtomicUsize,
    /// When set, the race grace (`take_replaced`) fails as a database error would (#853).
    pub fail_grace: AtomicBool,
    /// What another request does once a renewal or a raced use has read what it needs, before the token it found is used (#1398).
    pub meanwhile: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl FakeSessions {
    /// Move the clock forward (every timeout is measured on it).
    pub fn advance(&self, secs: i64) {
        if let Ok(mut o) = self.offset.lock() {
            *o += secs;
        }
    }

    fn refuse_delete(&self) -> ApiResult<()> {
        if self.fail_delete.load(Ordering::SeqCst) {
            return Err(ApiError::internal("the fake database refused the delete"));
        }
        Ok(())
    }

    /// As the database's trigger: `token_hash` of session `id` (when given), and the replaced token it kept, stop working as `kind`.
    fn spend(&self, id: &str, token_hash: Option<&str>, kind: Spent) -> ApiResult<()> {
        let mut previous = locked(&self.previous)?;
        let mut spent = locked(&self.spent)?;
        for (hash, _) in previous.iter().filter(|(_, (was, _))| was == id) {
            spent.insert(hash.clone(), kind);
        }
        previous.retain(|_, (was, _)| was != id);
        if let Some(hash) = token_hash {
            spent.insert(hash.into(), kind);
        }
        Ok(())
    }

    /// Remove the sessions `gone` picks, each with its tokens spent as ended; how many went.
    fn remove(&self, gone: impl Fn(&Session) -> bool) -> ApiResult<u64> {
        self.refuse_delete()?;
        let mut all = locked(&self.sessions)?;
        let removed: Vec<Session> = all.values().filter(|s| gone(s)).cloned().collect();
        all.retain(|_, s| !gone(s));
        for s in &removed {
            self.spend(&s.id, Some(&s.token_hash), Spent::Ended)?;
        }
        Ok(removed.len() as u64)
    }

    fn now(&self) -> f64 {
        let real = crate::shared::clock::now_secs() as f64;
        real + self.offset.lock().map(|o| *o as f64).unwrap_or(0.0)
    }

    /// Whether session `id` is within its absolute end and `idle` seconds of activity, and, when
    /// `refresh` is set, within its refresh token's expiry.
    fn alive(&self, id: &str, idle: f64, refresh: bool) -> bool {
        let now = self.now();
        let stamps = self
            .stamps
            .lock()
            .map(|s| s.get(id).copied())
            .unwrap_or(None);
        stamps.is_some_and(|(abs, last, exp)| {
            (exp > now || !refresh) && abs > now && last > now - idle
        })
    }
}

fn stamp_for(n: usize) -> String {
    format!("2026-11-25T10:{:02}:00Z", n % 60)
}

impl FakeSessions {
    /// As a save that raises a person's version and keeps one session does in its transaction: the session `id` of `user` moves
    /// to `version` when its own version is exactly one lower. Answers whether it moved.
    pub fn carry(&self, user: &str, id: &str, version: i64) -> bool {
        let Ok(mut all) = self.sessions.lock() else {
            return false;
        };
        let one_lower =
            |s: &&mut Session| s.id == id && s.user_id == user && s.token_version == version - 1;
        all.values_mut()
            .find(one_lower)
            .map(|s| s.token_version = version)
            .is_some()
    }
}

#[async_trait]
impl SessionRepository for FakeSessions {
    async fn insert(&self, s: NewSession<'_>) -> ApiResult<f64> {
        let now = self.now();
        let mut all = locked(&self.sessions)?;
        let n = all.len();
        let mut stamps = locked(&self.stamps)?;
        let abs = match (s.absolute_until, stamps.get(s.id)) {
            (Some(_), Some((abs, _, _))) => *abs,
            _ => now + s.absolute_secs,
        };
        let expires = (now + s.ttl_secs).min(abs);
        stamps.insert(s.id.into(), (abs, now, expires));
        all.insert(
            s.token_hash.into(),
            Session {
                token_hash: s.token_hash.into(),
                id: s.id.into(),
                user_id: s.user_id.into(),
                valid: true,
                user_agent: s.user_agent.into(),
                ip_address: s.ip_address.map(String::from),
                created: s.created.map_or_else(|| stamp_for(n), String::from),
                last_active: stamp_for(n),
                absolute_until: "fake".into(),
                persistent: s.persistent,
                token_version: s.token_version,
            },
        );
        Ok(expires - now)
    }
    async fn renew(&self, r: Renew<'_>) -> ApiResult<Attempt<Renewed>> {
        self.renew_as_checked(r)
    }
    async fn holder(&self, token_hash: &str) -> ApiResult<Option<Holder>> {
        let raced = locked(&self.previous)?.get(token_hash).cloned();
        let raced = raced.filter(|(_, until)| *until > self.now());
        let all = locked(&self.sessions)?;
        let raced = raced.and_then(|(id, _)| all.values().find(|s| s.id == id));
        let held = all.get(token_hash).or(raced);
        Ok(held.map(|s| Holder {
            user: s.user_id.clone(),
            session: s.id.clone(),
        }))
    }
    async fn take_replaced(&self, r: Race<'_>) -> ApiResult<Attempt<()>> {
        self.take_replaced_calls.fetch_add(1, Ordering::SeqCst);
        if self.fail_grace.load(Ordering::SeqCst) {
            return Err(ApiError::internal("the fake database refused the grace"));
        }
        self.race_as_checked(r)
    }
    async fn spent(&self, token_hash: &str, _idle_secs: f64) -> ApiResult<Option<Spent>> {
        if self.fail_spent.load(Ordering::SeqCst) {
            return Err(ApiError::internal("the fake database refused the read"));
        }
        let replaced = locked(&self.previous)?.get(token_hash).cloned();
        if let Some((id, _)) = replaced {
            if locked(&self.sessions)?.values().any(|s| s.id == id) {
                return Ok(Some(Spent::Replaced));
            }
        }
        Ok(locked(&self.spent)?.get(token_hash).copied())
    }
    async fn delete(&self, token_hash: &str) -> ApiResult<bool> {
        Ok(self.remove(|s| s.token_hash == token_hash)? > 0)
    }
    async fn delete_for_user(&self, user_id: &str, checked: &Checked) -> ApiResult<u64> {
        as_checked(&self.roles, user_id, checked)?;
        self.remove(|s| s.user_id == user_id)
    }
    async fn delete_others(&self, user_id: &str, keep: &str) -> ApiResult<u64> {
        self.remove(|s| s.user_id == user_id && s.id != keep)
    }
    async fn delete_one(&self, user_id: &str, id: &str, checked: &Checked) -> ApiResult<bool> {
        as_checked(&self.roles, user_id, checked)?;
        Ok(self.remove(|s| s.user_id == user_id && s.id == id)? > 0)
    }
    async fn list(&self, user_id: &str) -> ApiResult<Vec<Session>> {
        let mut list: Vec<Session> = locked(&self.sessions)?
            .values()
            .filter(|s| s.user_id == user_id && self.alive(&s.id, f64::MAX, true))
            .cloned()
            .collect();
        list.sort_by(|a, b| b.last_active.cmp(&a.last_active).then(a.id.cmp(&b.id)));
        Ok(list)
    }
    async fn touch(&self, id: &str, idle_secs: f64) -> ApiResult<bool> {
        let there = locked(&self.sessions)?.values().any(|s| s.id == id);
        if !(there && self.alive(id, idle_secs, false)) {
            return Ok(false);
        }
        let now = self.now();
        if let Some(st) = locked(&self.stamps)?.get_mut(id) {
            st.1 = now;
        }
        Ok(true)
    }
    async fn rotate(
        &self,
        id: &str,
        new_hash: &str,
        ttl_secs: f64,
        version: Option<i64>,
    ) -> ApiResult<Option<Rotated>> {
        if self.fail_rotate.load(Ordering::SeqCst) {
            return Ok(None);
        }
        let mut all = locked(&self.sessions)?;
        let behind = |s: &Session| version.is_some_and(|v| s.token_version != v - 1);
        let found = all.iter().find(|(_, s)| s.id == id && !behind(s));
        let Some(old) = found.map(|(k, _)| k.clone()) else {
            return Ok(None);
        };
        let Some(mut session) = all.remove(&old) else {
            return Ok(None);
        };
        let now = self.now();
        let mut stamps = locked(&self.stamps)?;
        let Some(st) = stamps.get_mut(id) else {
            return Ok(None);
        };
        if st.0 <= now {
            return Ok(None);
        }
        st.2 = (now + ttl_secs).min(st.0);
        let rotated = Rotated {
            persistent: session.persistent,
            secs: st.2 - now,
        };
        let old_hash = std::mem::replace(&mut session.token_hash, new_hash.into());
        session.token_version = version.unwrap_or(session.token_version);
        all.insert(new_hash.into(), session);
        drop((all, stamps));
        self.spend(id, Some(&old_hash), Spent::Replaced)?;
        Ok(Some(rotated))
    }
}
