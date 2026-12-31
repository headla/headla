//! Small counters and locks with a lifetime, shared by every instance (used by
//! the sign-in rate limit). Each call is None when Redis is unreachable, and the
//! caller then counts in memory instead.

use crate::Cache;

/// One step of Redis for [`Cache::count_down`]: KEYS = counter, epoch, lock; ARGV = the epoch of the attempt, 1 to unlock.
/// Nothing changes when the counter started again since the attempt (another epoch, issue #831); a counter that reaches 0
/// is removed with its epoch, so none is left without its lifetime.
const COUNT_DOWN: &str = r"
if (redis.call('GET', KEYS[2]) or '0') ~= ARGV[1] then return 0 end
local n = redis.call('DECR', KEYS[1])
if n <= 0 then redis.call('DEL', KEYS[1], KEYS[2]) end
if ARGV[2] == '1' then redis.call('DEL', KEYS[3]) end
return 1
";

/// One step of Redis for [`Cache::renew`]: the counter and its epoch keep the same lifetime.
const RENEW: &str =
    "redis.call('EXPIRE', KEYS[1], ARGV[1]) redis.call('EXPIRE', KEYS[2], ARGV[1]) return 1";

/// One step of Redis for [`Cache::count_attempt`]: KEYS = counter, lock, epoch; ARGV = lifetime, first count that locks, the
/// ladder. A counter that starts gets a new epoch (the server time in microseconds) with the same lifetime.
const COUNT_ATTEMPT: &str = r"
local left = redis.call('PTTL', KEYS[2])
if left > 0 then return {0, math.ceil(left / 1000), 0} end
local n = redis.call('INCR', KEYS[1])
if n == 1 then
  local t = redis.call('TIME')
  redis.call('SET', KEYS[3], t[1] .. string.format('%06d', tonumber(t[2])), 'EX', ARGV[1])
end
if redis.call('TTL', KEYS[1]) < 0 then redis.call('EXPIRE', KEYS[1], ARGV[1]) end
local epoch = tonumber(redis.call('GET', KEYS[3]) or '0')
local from = tonumber(ARGV[2])
if n < from or #ARGV < 3 then return {1, 0, epoch} end
local secs = tonumber(ARGV[math.min(n - from, #ARGV - 3) + 3])
if secs <= 0 then return {1, 0, epoch} end
redis.call('SET', KEYS[2], '1', 'EX', secs)
return {1, secs, epoch}
";

/// What [`Cache::count_attempt`] counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counted {
    /// Seconds the attempt locked the counter for; 0 when it set no lock.
    pub lock: u64,
    /// The epoch of the counter: it changes each time the counter starts again (it ran out or was forgotten), so a late
    /// [`Cache::count_down`] of an older attempt changes nothing (issue #831). 0 for a counter that [`Cache::count_up`] started.
    pub epoch: u64,
}

impl Cache {
    fn scoped(&self, name: &str) -> String {
        format!("{}limit:{}", self.prefix, name)
    }

    /// Add one to the counter `name` and keep it for `ttl_secs` from now.
    /// Returns the new count.
    pub async fn count_up(&self, name: &str, ttl_secs: u64) -> Option<i64> {
        let mut incr = redis::cmd("INCR");
        incr.arg(self.scoped(name));
        let count: i64 = self.run(incr).await?;
        let mut expire = redis::cmd("EXPIRE");
        expire.arg(self.scoped(name)).arg(ttl_secs);
        let _: Option<i64> = self.run(expire).await;
        Some(count)
    }

    /// Lock `name` for `secs` seconds.
    pub async fn lock_for(&self, name: &str, secs: u64) -> Option<()> {
        let mut c = redis::cmd("SET");
        c.arg(self.scoped(&format!("lock:{name}")))
            .arg("1")
            .arg("EX")
            .arg(secs.max(1));
        let _: String = self.run(c).await?;
        Some(())
    }

    /// Count one attempt on `name` and check it, in one step (issue #749): `Err(seconds left)` while `name` is locked, and
    /// nothing is counted then; else `Ok` with what it counted ([`Counted`]). The counter gets its lifetime `memory_secs` only when it has none, so an
    /// attempt alone never makes the earlier ones last longer ([`Cache::renew`] does that). From the count `lock_from` on, the
    /// attempt locks `name` for `ladder[count - lock_from]` seconds (the last step for every count past the ladder) and `lock`
    /// says how long; else `lock` is 0.
    pub async fn count_attempt(
        &self,
        name: &str,
        memory_secs: u64,
        lock_from: u32,
        ladder: &[u64],
    ) -> Option<Result<Counted, u64>> {
        let mut c = redis::cmd("EVAL");
        c.arg(COUNT_ATTEMPT)
            .arg(3)
            .arg(self.scoped(name))
            .arg(self.scoped(&format!("lock:{name}")))
            .arg(self.scoped(&format!("epoch:{name}")))
            .arg(memory_secs)
            .arg(lock_from)
            .arg(ladder);
        let (counted, secs, epoch): (i64, i64, i64) = self.run(c).await?;
        let secs = u64::try_from(secs).unwrap_or(0);
        Some(if counted == 1 {
            Ok(Counted {
                lock: secs,
                epoch: u64::try_from(epoch).unwrap_or(0),
            })
        } else {
            Err(secs.max(1))
        })
    }

    /// Keep the counter `name` and its epoch for `ttl_secs` from now (nothing when there is no such counter).
    pub async fn renew(&self, name: &str, ttl_secs: u64) -> Option<()> {
        let mut c = redis::cmd("EVAL");
        c.arg(RENEW)
            .arg(2)
            .arg(self.scoped(name))
            .arg(self.scoped(&format!("epoch:{name}")))
            .arg(ttl_secs);
        let _: i64 = self.run(c).await?;
        Some(())
    }

    /// Take back one attempt of the epoch `epoch` from the counter `name`, and end its lock when `unlock`, in one step.
    /// `Some(false)` when the counter started again since that attempt: then nothing changes (issue #831).
    pub async fn count_down(&self, name: &str, epoch: u64, unlock: bool) -> Option<bool> {
        let mut c = redis::cmd("EVAL");
        c.arg(COUNT_DOWN)
            .arg(3)
            .arg(self.scoped(name))
            .arg(self.scoped(&format!("epoch:{name}")))
            .arg(self.scoped(&format!("lock:{name}")))
            .arg(epoch.to_string())
            .arg(if unlock { "1" } else { "0" });
        let done: i64 = self.run(c).await?;
        Some(done == 1)
    }

    /// End the lock of `name` (its counter stays).
    pub async fn unlock(&self, name: &str) -> Option<()> {
        let mut c = redis::cmd("DEL");
        c.arg(self.scoped(&format!("lock:{name}")));
        let _: i64 = self.run(c).await?;
        Some(())
    }

    /// Seconds left on the lock of `name`: Some(0) when it is not locked.
    pub async fn lock_left(&self, name: &str) -> Option<u64> {
        let mut c = redis::cmd("TTL");
        c.arg(self.scoped(&format!("lock:{name}")));
        let left: i64 = self.run(c).await?;
        Some(u64::try_from(left).unwrap_or(0))
    }

    /// Forget the counter, its epoch and the lock of `name`.
    pub async fn forget(&self, name: &str) -> Option<()> {
        let mut c = redis::cmd("DEL");
        c.arg(self.scoped(name))
            .arg(self.scoped(&format!("lock:{name}")))
            .arg(self.scoped(&format!("epoch:{name}")));
        let _: i64 = self.run(c).await?;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use crate::Cache;

    #[tokio::test]
    async fn without_redis_every_call_gives_none() {
        let c = Cache::new("redis://127.0.0.1:1", "headla:t:");
        assert_eq!(c.count_up("ip:1.2.3.4", 60).await, None);
        assert_eq!(c.lock_left("ip:1.2.3.4").await, None);
        assert_eq!(c.lock_for("ip:1.2.3.4", 60).await, None);
        assert_eq!(c.forget("ip:1.2.3.4").await, None);
        assert_eq!(c.count_attempt("ip:1.2.3.4", 60, 1, &[60]).await, None);
        assert_eq!(c.renew("ip:1.2.3.4", 60).await, None);
        assert_eq!(c.count_down("ip:1.2.3.4", 0, true).await, None);
        assert_eq!(c.unlock("ip:1.2.3.4").await, None);
    }
}
