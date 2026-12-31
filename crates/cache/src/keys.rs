//! Generation-numbered keys and plain reads and writes.

use crate::Cache;
use std::sync::atomic::Ordering;

impl Cache {
    pub(crate) fn generation_key(&self) -> String {
        format!("{}gen", self.prefix)
    }

    /// Current generation, or None when Redis is unreachable (then nothing is cached).
    pub async fn generation(&self) -> Option<i64> {
        let mut c = redis::cmd("GET");
        c.arg(self.generation_key());
        let v: Option<Option<i64>> = self.run(c).await;
        v.map(|g| g.unwrap_or(0))
    }

    /// `<prefix><kind>:<generation>:<rest>`
    pub fn key(&self, generation: i64, kind: &str, rest: &str) -> String {
        format!("{}{}:{}:{}", self.prefix, kind, generation, rest)
    }

    pub async fn get(&self, key: &str) -> Option<String> {
        let mut c = redis::cmd("GET");
        c.arg(key);
        let v: Option<Option<String>> = self.run(c).await;
        let found = v.flatten();
        let counter = if found.is_some() {
            &self.stats.hits
        } else {
            &self.stats.misses
        };
        counter.fetch_add(1, Ordering::Relaxed);
        found
    }

    pub async fn set(&self, key: &str, value: &str, ttl_secs: u64) {
        let mut c = redis::cmd("SET");
        c.arg(key).arg(value).arg("EX").arg(ttl_secs);
        let _: Option<String> = self.run(c).await;
    }
}

#[cfg(test)]
mod tests {
    use crate::Cache;

    #[test]
    fn keys_carry_prefix_and_generation() {
        let c = Cache::new("redis://127.0.0.1:1", "headla:t:");
        assert_eq!(c.key(7, "items", "abc"), "headla:t:items:7:abc");
        assert_eq!(c.generation_key(), "headla:t:gen");
    }
}
