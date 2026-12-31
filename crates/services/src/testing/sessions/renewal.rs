//! The renewal and the raced use of the fake session repository, which decide as the statements of the database do.

use super::super::people::locked;
use super::FakeSessions;
use headla_core::*;
use headla_db::{Attempt, Race, Renew, Renewed, Spent};

impl FakeSessions {
    /// Do the planned `meanwhile`, once.
    fn meanwhile(&self) -> ApiResult<()> {
        let planned = locked(&self.meanwhile)?.take();
        if let Some(change) = planned {
            change();
        }
        Ok(())
    }

    /// As `found!` of the database: whether `session` may be used by a caller who read the person's token version as `version`.
    fn found(&self, session: &Session, idle: f64, version: i64) -> ApiResult<Attempt<()>> {
        if !self.alive(&session.id, idle, true) {
            return Ok(Attempt::Expired);
        }
        let people = locked(&self.people)?;
        let person = people.iter().find(|u| u.id == session.user_id);
        let behind = |u: &User| u.status != "active" || u.token_version > session.token_version;
        Ok(match person {
            None => Attempt::Unknown,
            Some(u) if behind(u) => Attempt::Ended,
            Some(_) if session.token_version != version => Attempt::Moved,
            Some(_) => Attempt::Done(()),
        })
    }

    pub(super) fn renew_as_checked(&self, r: Renew<'_>) -> ApiResult<Attempt<Renewed>> {
        if locked(&self.sessions)?.contains_key(r.old_hash) {
            self.meanwhile()?;
        }
        let Some(mut session) = locked(&self.sessions)?.get(r.old_hash).cloned() else {
            return Ok(Attempt::Unknown);
        };
        match self.found(&session, r.idle_secs, r.version)? {
            Attempt::Done(()) => {}
            Attempt::Moved => return Ok(Attempt::Moved),
            Attempt::Unknown => return Ok(Attempt::Unknown),
            gone => {
                // As the database: a session that expired or ended is removed, never renewed.
                locked(&self.sessions)?.remove(r.old_hash);
                self.spend(&session.id, Some(r.old_hash), Spent::Ended)?;
                let expired = gone == Attempt::Expired;
                return Ok(if expired {
                    Attempt::Expired
                } else {
                    Attempt::Ended
                });
            }
        }
        let now = self.now();
        let secs = match locked(&self.stamps)?.get_mut(&session.id) {
            Some(st) => {
                (st.1, st.2) = (now, (now + r.ttl_secs).min(st.0));
                st.2 - now
            }
            None => 0.0,
        };
        let (id, persistent) = (session.id.clone(), session.persistent);
        session.token_hash = r.new_hash.into();
        let mut all = locked(&self.sessions)?;
        all.remove(r.old_hash);
        all.insert(r.new_hash.into(), session);
        drop(all);
        self.spend(&id, None, Spent::Replaced)?;
        locked(&self.previous)?.insert(r.old_hash.into(), (id, now + r.grace_secs));
        Ok(Attempt::Done(Renewed { persistent, secs }))
    }

    pub(super) fn race_as_checked(&self, r: Race<'_>) -> ApiResult<Attempt<()>> {
        let kept = locked(&self.previous)?.get(r.token_hash).cloned();
        let Some((id, _)) = kept.filter(|(_, until)| *until > self.now()) else {
            return Ok(Attempt::Unknown);
        };
        self.meanwhile()?;
        let own = |s: &&Session| s.id == id && s.user_agent == r.user_agent;
        let Some(session) = locked(&self.sessions)?.values().find(own).cloned() else {
            return Ok(Attempt::Unknown);
        };
        let found = self.found(&session, r.idle_secs, r.version)?;
        match found {
            // As the database: the grace ends, and the digest stays known as a replaced token (issue #751).
            Attempt::Done(()) | Attempt::Expired => {
                locked(&self.previous)?.insert(r.token_hash.into(), (id, f64::MIN));
            }
            Attempt::Ended => {
                locked(&self.sessions)?.remove(&session.token_hash);
                self.spend(&id, Some(&session.token_hash), Spent::Ended)?;
            }
            Attempt::Moved | Attempt::Unknown => {}
        }
        Ok(found)
    }
}
