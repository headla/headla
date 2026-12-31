//! Time zones read by the database's zone rules (issue #109, review 2), against PostgreSQL: the days of the activity filter are days
//! of the reader's zone, not of UTC; and the offset a zone had at a moment follows its summer time, as the emails need it.
//!
//! New file: the closest test, `entries_filter_by_action_user_collection_and_day` in `history.rs`, filters by day in UTC; that file
//! is at its size limit, and the zone needs a part of its own (two zones 25 hours apart, so one day string is never the same day).
//! No test read a zone's offset from the database before.

use headla_core::time::{epoch_of, parse_iso, stamp_of, Zone};
use headla_core::{ActivityQuery, ApiResult, Caller, Key};
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::json;

/// The day of the UTC instant `iso` in a zone `east_hours` east of UTC (a zone without summer time).
fn day_in(iso: &str, east_hours: i64) -> String {
    let secs = parse_iso(iso).and_then(|t| epoch_of(&t)).unwrap_or(0) + east_hours * 3600;
    let t = stamp_of(secs);
    format!("{:04}-{:02}-{:02}", t.year, t.month, t.day)
}

/// The ids of the entries on `day` in the zone `zone` (None: UTC), or the refusal.
async fn ids_on(env: &Env, admin: &Caller, day: &str, zone: Option<&str>) -> ApiResult<Vec<i64>> {
    let q = ActivityQuery {
        limit: -1,
        from: Some(day.into()),
        to: Some(day.into()),
        zone: zone.map(String::from),
        ..Default::default()
    };
    let list = env.services.activity.list(&q, admin).await?;
    Ok(list.into_iter().map(|a| a.id).collect())
}

#[tokio::test]
async fn a_day_is_read_in_the_zone_the_filter_names() {
    with_env(true, |env| async move {
        let admin = env.caller("admin@example.com", ADMIN_PW).await.unwrap();
        let items = &env.services.items;
        items
            .update("articles", Key::Number(2), &json!({"title": "Two"}), &admin)
            .await
            .unwrap();
        let newest = ActivityQuery {
            limit: 1,
            ..Default::default()
        };
        let entry = env
            .services
            .activity
            .list(&newest, &admin)
            .await
            .unwrap()
            .remove(0);
        // Kiritimati is UTC+14 all year, Pago Pago UTC-11: one day string is never the same day in both.
        let day = day_in(&entry.timestamp, 14);
        let on = |zone| ids_on(&env, &admin, &day, zone);
        let there = on(Some("Pacific/Kiritimati")).await.unwrap();
        assert!(
            there.contains(&entry.id),
            "{day} in Kiritimati holds {}",
            entry.timestamp
        );
        let elsewhere = on(Some("Pacific/Pago_Pago")).await.unwrap();
        assert!(
            !elsewhere.contains(&entry.id),
            "{day} in Pago Pago does not hold {}",
            entry.timestamp
        );
        // An old name is read as its zone; a name that is no zone is refused, never sent to the database.
        let old = on(Some("Pacific/Samoa")).await.unwrap();
        assert_eq!(old, elsewhere, "Pacific/Samoa links to Pacific/Pago_Pago");
        for bad in ["Mars/Base", "UTC'; DROP TABLE x; --", ""] {
            assert!(on(Some(bad)).await.is_err(), "{bad:?} is no zone");
        }
        // No zone: the days are UTC's, as before.
        let utc = on(None).await.unwrap();
        assert_eq!(utc.contains(&entry.id), day == day_in(&entry.timestamp, 0));
    })
    .await;
}

/// Seconds since 1970 of the UTC instant `iso`.
fn secs(iso: &str) -> i64 {
    parse_iso(iso).and_then(|t| epoch_of(&t)).unwrap_or(0)
}

#[tokio::test]
async fn a_zone_has_the_offset_of_its_summer_or_winter_time_at_each_moment() {
    with_env(true, |env| async move {
        let settings = &env.repos.settings;
        let at = |iso: &'static str, zone: &'static str| async move {
            settings.offset_at(secs(iso), zone).await.unwrap()
        };
        assert_eq!(
            at("2026-01-15T12:00:00Z", "America/New_York").await,
            Some(-300)
        );
        assert_eq!(
            at("2026-07-15T12:00:00Z", "America/New_York").await,
            Some(-240)
        );
        // The hour Berlin's clock goes forward: one second before it +01:00, at it +02:00.
        assert_eq!(at("2026-03-29T00:59:59Z", "Europe/Berlin").await, Some(60));
        assert_eq!(at("2026-03-29T01:00:00Z", "Europe/Berlin").await, Some(120));
        assert_eq!(at("2026-07-15T12:00:00Z", "Asia/Yangon").await, Some(390));
        // Issue #1001: the clock an email says, across the change in spring and the hour that happens twice in autumn.
        let berlin = |iso: &'static str| async move {
            let east_minutes = at(iso, "Europe/Berlin").await.unwrap();
            let name = "Europe/Berlin".to_string();
            Zone { name, east_minutes }.moment(secs(iso))
        };
        for (iso, clock) in [
            ("2026-03-29T00:59:59Z", "2026-03-29 01:59 UTC+01:00"),
            ("2026-03-29T01:00:00Z", "2026-03-29 03:00 UTC+02:00"),
            ("2026-10-25T00:30:00Z", "2026-10-25 02:30 UTC+02:00"),
            ("2026-10-25T01:30:00Z", "2026-10-25 02:30 UTC+01:00"),
        ] {
            assert_eq!(berlin(iso).await, format!("{clock} (Europe/Berlin)"));
        }
        assert!(
            settings.offset_at(0, "Mars/Base").await.is_err(),
            "a name that is no zone"
        );
    })
    .await;
}
