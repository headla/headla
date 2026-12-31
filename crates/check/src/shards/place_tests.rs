//! Tests of where a shard runs: two shards never share a database, a Redis database or a port.

use super::*;

const PG: &str = "postgres://me:p%2Fw@db:5432/headla?sslmode=require";

#[test]
fn a_shard_has_a_database_and_a_redis_database_of_its_own_and_shard_0_has_the_ones_of_the_run() {
    let at = |k| Place::of(k, PG, "redis://:pw@cache:6379/2").unwrap();
    assert_eq!(at(0).database_url, PG);
    assert_eq!(at(0).redis_url, "redis://:pw@cache:6379/2");
    assert_eq!(
        at(3).database_url,
        "postgres://me:p%2Fw@db:5432/headla_s3?sslmode=require"
    );
    assert_eq!(at(3).redis_url, "redis://:pw@cache:6379/5");
    // The sweep of one shard removes the bytes its own database does not name, so the files of the others lie elsewhere (issue #1522).
    assert_eq!(at(0).files_dir, None);
    let folders = [1, 2, 3].map(|k| at(k).files_dir.unwrap());
    assert!(folders[0] != folders[1] && folders[1] != folders[2] && folders[0] != folders[2]);
}

#[test]
fn no_two_shards_share_a_database_or_a_redis_database_whatever_the_numbers_of_the_run_are() {
    let long = format!("postgres://db/{}", "a".repeat(63));
    for redis in [
        "redis://h:6379",
        "redis://h:6379/",
        "redis://h/15",
        "redis://h/30?protocol=resp3",
    ] {
        for pg in [PG, long.as_str()] {
            let shards = 0..u32::try_from(crate::shards::MOST).unwrap();
            let all: Vec<Place> = shards.map(|k| Place::of(k, pg, redis).unwrap()).collect();
            for (i, a) in all.iter().enumerate() {
                for b in &all[i + 1..] {
                    assert_ne!(a.database_url, b.database_url);
                    assert_ne!(a.redis_url, b.redis_url);
                }
            }
        }
    }
    // PostgreSQL cuts a name at 63 bytes: a longer one would lose the end that tells the shards apart.
    let name = Place::of(1, &long, "redis://h").unwrap().database_url;
    assert_eq!(name.rsplit('/').next().map(str::len), Some(63));
    // The numbers stay among the sixteen the run is in, which exist.
    assert!(Place::of(1, PG, "redis://h/15")
        .unwrap()
        .redis_url
        .ends_with("/0"));
    assert!(Place::of(3, PG, "redis://h/30?protocol=resp3")
        .unwrap()
        .redis_url
        .ends_with("/17?protocol=resp3"));
}

#[test]
fn an_address_without_a_database_is_refused_for_the_second_shard() {
    assert!(Place::of(1, "postgres://db", "redis://h").is_err());
    assert!(Place::of(1, PG, "redis://h/two").is_err());
    assert!(Place::of(1, PG, "redis+unix:///run/redis.sock").is_err());
}

/// A new test: the closest, `a_shard_has_a_database_and_a_redis_database_of_its_own_and_shard_0_has_the_ones_of_the_run`, only builds
/// addresses; this one starts the servers of two shards at the same time and asks PostgreSQL where each one is.
#[tokio::test]
#[ignore = "starts two servers in this process (PostgreSQL and Redis); the cloud runs it"]
async fn the_servers_of_two_shards_have_ports_and_databases_of_their_own() {
    let run = headla::Config::from_env().unwrap();
    let mut seen = vec![];
    for k in 0..2 {
        let place = Place::of(k, &run.database_url, &run.redis_url).unwrap();
        place
            .prepare(k, run.database_ca_file.as_deref())
            .await
            .unwrap();
        let cfg = headla::Config {
            database_url: place.database_url,
            redis_url: place.redis_url,
            ..headla::Config::for_check(std::process::id(), &format!("place{k}"), false).unwrap()
        };
        let (started, base) = crate::runner::serve_local(cfg).await.unwrap();
        let name: String = sqlx::query_scalar("SELECT current_database()::text")
            .fetch_one(&started.db.pool)
            .await
            .unwrap();
        seen.push((started, base, name));
    }
    for (started, ..) in &seen {
        started.discard().await;
    }
    assert_ne!(seen[0].1, seen[1].1, "the same port");
    assert_ne!(seen[0].2, seen[1].2, "the same database");
    assert!(seen[1].2.ends_with("_s1"), "{}", seen[1].2);
}
