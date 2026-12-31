//! The rule variable `today` (issue #1137) against PostgreSQL: the first moment of today in the project's default time zone, for every
//! kind of caller, in direct SQL and in a list.
//!
//! New file: the closest tests are `direct_sql_sees_only_allowed_rows` in `rls.rs` (rules on fixed values, no zone) and
//! `a_day_is_read_in_the_zone_the_filter_names` in `zones.rs` (the reader's zone in a query, no rule). Neither has a project with a
//! zone and a rule about a moment. The expected edges are worked out here from the clock, never by the SQL under test.

mod request_sql_common;
mod today_common;

use headla_core::{Caller, SettingsPatch, AUTHENTICATED_ROLE};
use headla_db::query::condition_sql;
use headla_testkit::{with_env, Env};
use request_sql_common::count_as;
use serde_json::{json, Value};
use sqlx::AssertSqlSafe;
use today_common::{events, plant, public_reads_from_today_on};

const DAY: i64 = 86_400;

/// Zones people can choose that have no summer time, with their hours east of UTC; their days start at four different moments.
const ZONES: [(&str, i64); 4] = [
    ("Pacific/Pago_Pago", -11),
    ("America/Sao_Paulo", -3),
    ("Africa/Nairobi", 3),
    ("Asia/Tokyo", 9),
];

/// The first second of the day that `now` falls on, `east` hours east of UTC.
fn start_of_day(now: i64, east: i64) -> i64 {
    (now + east * 3600).div_euclid(DAY) * DAY - east * 3600
}

/// Two zones where midnight is more than an hour away, so no day ends while a test runs.
fn quiet_zones(now: i64) -> [(&'static str, i64); 2] {
    let mut quiet = ZONES.into_iter().filter(|(_, east)| {
        let into = now - start_of_day(now, *east);
        (3600..DAY - 3600).contains(&into)
    });
    [quiet.next().unwrap(), quiet.next().unwrap()]
}

async fn clock(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT floor(extract(epoch FROM now()))::bigint")
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

/// The project's zone, saved the way the settings page does.
async fn choose_zone(env: &Env, zone: Value) {
    let patch = SettingsPatch::from_json(&json!({"default_time_zone": zone})).unwrap();
    let sys = Caller::system(None);
    env.services.settings.update(&patch, &sys).await.unwrap();
}

/// The project's zone as the column holds it, for the names the settings do not offer.
async fn store_zone(env: &Env, zone: &str) {
    sqlx::query("UPDATE headla_settings SET default_time_zone = $1 WHERE id = 1")
        .bind(zone)
        .execute(&env.db.pool)
        .await
        .unwrap();
}

/// The clock and `auth.today()` in one request of `caller`, in seconds since 1970.
async fn today_of(env: &Env, caller: &Caller) -> Result<(i64, i64), String> {
    let mut tx = env.db.request_tx(caller).await.map_err(|e| e.to_string())?;
    sqlx::query_as(
        "SELECT floor(extract(epoch FROM now()))::bigint, extract(epoch FROM auth.today())::bigint",
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| e.to_string())
}

/// A signed-in person, an API token, a visitor and the server itself.
fn every_kind_of_caller() -> [Caller; 4] {
    let person = Caller {
        user: Some("018f0000-0000-7000-8000-0000000005f6".into()),
        roles: vec![AUTHENTICATED_ROLE.into()],
        ..Caller::anon()
    };
    let token = Caller {
        token: Some("t1".into()),
        roles: vec!["a-role".into()],
        ..Caller::anon()
    };
    [person, token, Caller::anon(), Caller::system(None)]
}

const EVENTS: &str = "SELECT count(*) FROM articles WHERE title = 'event'";

#[tokio::test]
async fn today_follows_the_projects_zone() {
    with_env(false, |env| async move {
        let mut starts = vec![];
        // The two ends of the map, 26 hours apart: at every moment their days start at different moments.
        for (zone, east) in [("Pacific/Kiritimati", 14), ("Etc/GMT+12", -12)] {
            store_zone(&env, zone).await;
            let (now, today) = today_of(&env, &Caller::anon()).await.unwrap();
            assert_eq!(today, start_of_day(now, east), "{zone}");
            starts.push(today);
        }
        assert_ne!(starts[0], starts[1]);
    })
    .await;
}

#[tokio::test]
async fn today_is_utc_when_the_project_has_no_zone() {
    with_env(false, |env| async move {
        let (now, today) = today_of(&env, &Caller::anon()).await.unwrap();
        assert_eq!(today, start_of_day(now, 0), "no zone was ever chosen");
        store_zone(&env, "").await;
        let (now, today) = today_of(&env, &Caller::anon()).await.unwrap();
        assert_eq!(today, start_of_day(now, 0), "an empty name");
    })
    .await;
}

#[tokio::test]
async fn an_anonymous_request_gets_the_projects_zone_too() {
    with_env(false, |env| async move {
        choose_zone(&env, json!("Asia/Tokyo")).await;
        for caller in every_kind_of_caller() {
            let (now, today) = today_of(&env, &caller).await.unwrap();
            assert_eq!(today, start_of_day(now, 9), "{:?}", caller.kind());
        }
    })
    .await;
}

#[tokio::test]
async fn the_claims_of_existing_callers_keep_their_other_fields() {
    with_env(false, |env| async move {
        choose_zone(&env, json!("Asia/Tokyo")).await;
        for caller in every_kind_of_caller() {
            let mut tx = env.db.request_tx(&caller).await.unwrap();
            let told: Value = sqlx::query_scalar("SELECT auth.claims()")
                .fetch_one(&mut *tx)
                .await
                .unwrap();
            let mut expected = caller.claims();
            expected["tz"] = json!("Asia/Tokyo");
            assert_eq!(told, expected, "only the zone is new");
        }
    })
    .await;
}

#[tokio::test]
async fn direct_sql_sees_only_rows_from_today_on() {
    with_env(true, |env| async move {
        public_reads_from_today_on(&env).await;
        let now = clock(&env).await;
        let [(zone, east), _] = quiet_zones(now);
        choose_zone(&env, json!(zone)).await;
        let edge = start_of_day(now, east);
        plant(&env, &[edge - 1]).await;
        assert_eq!(count_as(&env, &Caller::anon(), EVENTS).await, Ok(0));
        plant(&env, &[edge, edge + 1]).await;
        assert_eq!(count_as(&env, &Caller::anon(), EVENTS).await, Ok(2));
        let all = count_as(&env, &Caller::system(None), EVENTS).await;
        assert_eq!(all, Ok(3), "the row of yesterday is there");
    })
    .await;
}

#[tokio::test]
async fn changing_the_projects_zone_moves_the_edge_on_the_next_request() {
    with_env(true, |env| async move {
        public_reads_from_today_on(&env).await;
        let now = clock(&env).await;
        let zones = quiet_zones(now);
        let edges = zones.map(|(_, east)| start_of_day(now, east));
        // Between the two starts of today: read in one zone and not in the other.
        let event = (edges[0] + edges[1]) / 2;
        plant(&env, &[event]).await;
        for turn in [0, 1, 0] {
            choose_zone(&env, json!(zones[turn].0)).await;
            let seen = event >= edges[turn];
            let zone = zones[turn].0;
            assert_eq!(
                events(&env, &Caller::anon(), None).await,
                usize::from(seen),
                "the list, {zone}"
            );
            let direct = count_as(&env, &Caller::anon(), EVENTS).await;
            assert_eq!(direct, Ok(i64::from(seen)), "direct SQL, {zone}");
        }
        assert_ne!(event >= edges[0], event >= edges[1]);
    })
    .await;
}

#[tokio::test]
async fn a_zone_the_database_does_not_know_refuses_the_read() {
    with_env(true, |env| async move {
        public_reads_from_today_on(&env).await;
        store_zone(&env, "Mars/Base").await;
        let refused = count_as(&env, &Caller::anon(), EVENTS).await.unwrap_err();
        assert!(refused.contains("Mars/Base"), "{refused}");
        let authors = count_as(&env, &Caller::anon(), "SELECT count(*) FROM authors").await;
        assert!(authors.is_ok(), "a rule without `today` still works");
    })
    .await;
}

/// The clock of `zone` at `today` with each of `offsets`, and a second before it, all in one request.
async fn shown(env: &Env, zone: &str, offsets: &[i64]) -> Vec<(String, String)> {
    let snapshot = env.services.ctx.access().await.unwrap();
    let mut tx = env.db.request_tx(&Caller::anon()).await.unwrap();
    let mut all = vec![];
    for n in offsets {
        let rule = json!({"starts_at": {"_eq": {"_fn": "today", "offset": format!("{n}d")}}});
        let condition = condition_sql(&snapshot, "articles", &rule).unwrap();
        let (_, moment) = condition.split_once(" = ").unwrap();
        let sql = format!(
            "SELECT to_char(m AT TIME ZONE $1, 'YYYY-MM-DD HH24:MI:SS'),
                    to_char((m - interval '1 second') AT TIME ZONE $1, 'YYYY-MM-DD HH24:MI:SS')
             FROM (SELECT {moment} AS m) AS edge"
        );
        let clock = sqlx::query_as(AssertSqlSafe(sql)).bind(zone);
        all.push(clock.fetch_one(&mut *tx).await.unwrap());
    }
    all
}

/// These zones change their clock twice a year, so within a year of days one has 23 hours and one 25; every offset is still a
/// midnight, and the second before it is the last of the day before. In Havana and the Azores the clock goes back from 01:00 to
/// 00:00, so one day has two midnights: the first one counts (issue #1166).
#[tokio::test]
async fn an_offset_counts_days_of_the_calendar_across_summer_time() {
    with_env(true, |env| async move {
        public_reads_from_today_on(&env).await;
        let offsets: Vec<i64> = (0..=370).map(|n| -n).collect();
        for zone in ["Europe/Berlin", "Atlantic/Azores", "America/Havana"] {
            choose_zone(&env, json!(zone)).await;
            let shown = shown(&env, zone, &offsets).await;
            // Havana and the Azores skip a midnight in spring: that day starts at 01:00.
            let first = headla_core::time::parse_iso(&format!("{}Z", shown[0].0)).unwrap();
            let today = headla_core::time::epoch_of(&first).unwrap().div_euclid(DAY);
            for (n, (clock, before)) in offsets.iter().zip(&shown) {
                let day = |n: i64| headla_core::time::Date::from_days(today + n).iso();
                let midnight = format!("{} 00:00:00", day(*n));
                let skipped = zone != "Europe/Berlin" && *clock == format!("{} 01:00:00", day(*n));
                assert!(*clock == midnight || skipped, "{zone}, {n} days: {clock}");
                assert_eq!(
                    *before,
                    format!("{} 23:59:59", day(n - 1)),
                    "{zone}, {n} days"
                );
            }
        }
    })
    .await;
}
