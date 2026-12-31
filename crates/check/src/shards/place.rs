//! Where a shard runs (issue #1062): a database and a Redis database of its own on the servers the run was given, so nothing a step does in
//! one shard is seen in another, and a folder of its own for the files. Shard 0 has the ones of the run itself. The port needs no plan: every server of the self-test
//! listens on a free port that the system picks.

use headla::libs::db;
use std::path::PathBuf;

/// PostgreSQL cuts a name after this many bytes, silently.
const NAME_BYTES: usize = 63;

/// Redis has sixteen databases unless its configuration says more; a run in one of them stays in the sixteen it is in.
const REDIS_BLOCK: u32 = 16;

/// The addresses a shard is given in place of the ones of the run.
#[derive(Debug, PartialEq, Eq)]
pub struct Place {
    pub database_url: String,
    pub redis_url: String,
    /// The folder of the files, removed when the shard has ended; None: the one of the run. The sweep of a server removes what its own
    /// database does not name, so in one folder a shard would lose the pictures of the demo.
    pub files_dir: Option<PathBuf>,
}

impl Place {
    /// The place of shard `k` of a run on `database_url` and `redis_url`: `<db>_s<k>` and the `k`-th Redis database after the run's own.
    ///
    /// Another run may use the same Redis database: the keys of every run have a prefix of their own, as they always had.
    pub fn of(k: u32, database_url: &str, redis_url: &str) -> Result<Place, String> {
        if k == 0 {
            return Ok(Place {
                database_url: database_url.into(),
                redis_url: redis_url.into(),
                files_dir: None,
            });
        }
        Ok(Place {
            database_url: numbered_database(k, database_url)?,
            redis_url: numbered_redis(k, redis_url)?,
            files_dir: Some(
                std::env::temp_dir().join(format!("headla-files-{}-{k}", std::process::id())),
            ),
        })
    }

    /// Make the database of shard `k` when it is not there yet. It stays for the next run: every run works in a schema of its own in it
    /// and removes that schema, and a run that starts now may be about to use the database.
    pub async fn prepare(&self, k: u32, ca_file: Option<&str>) -> Result<(), String> {
        if k == 0 {
            return Ok(());
        }
        db::ensure_database(&self.database_url, ca_file)
            .await
            .map(|_| ())
            .map_err(|e| format!("the database of shard {k}: {e} (`--shards 1` needs only the one that is there)"))
    }
}

/// An address in three parts: up to the path, the path without its `/`, and the query with its `?`.
fn parts(url: &str) -> Option<(&str, &str, &str)> {
    let (url, query) = url.split_at(url.find('?').unwrap_or(url.len()));
    let host = url.find("://")? + 3;
    let slash = url[host..].find('/').map_or(url.len(), |i| host + i);
    Some((&url[..slash], url[slash..].trim_matches('/'), query))
}

fn numbered_database(k: u32, url: &str) -> Result<String, String> {
    let (server, name, query) = parts(url)
        .filter(|(_, name, _)| !name.is_empty())
        .ok_or("DATABASE_URL names no database, so the shards cannot have one of their own; use `--shards 1`")?;
    let end = format!("_s{k}");
    let kept: String = name.chars().take(NAME_BYTES - end.len()).collect();
    Ok(format!("{server}/{kept}{end}{query}"))
}

fn numbered_redis(k: u32, url: &str) -> Result<String, String> {
    let refused = "REDIS_URL is not a redis:// address with a database number, so the shards cannot have one of their own; use `--shards 1`";
    let (server, number, query) = parts(url)
        .filter(|(server, ..)| server.starts_with("redis://") || server.starts_with("rediss://"))
        .ok_or(refused)?;
    let own: u32 = if number.is_empty() {
        0
    } else {
        number.parse().map_err(|_| refused)?
    };
    let shifted = own - own % REDIS_BLOCK + (own % REDIS_BLOCK + k) % REDIS_BLOCK;
    Ok(format!("{server}/{shifted}{query}"))
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
