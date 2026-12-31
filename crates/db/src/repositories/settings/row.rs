//! The stored settings row as one statement reads it, and the `Settings` it becomes. One statement sees one moment, so a save that is
//! stored beside a read never shows in half of the settings (issue #1935).

use crate::db_err;
use headla_core::*;
use sqlx::{FromRow, PgConnection};

/// The columns of `headla_settings` that hold a setting.
#[derive(FromRow)]
struct Row {
    project_name: String,
    default_language: String,
    default_time_zone: Option<String>,
    signin_image_url: Option<String>,
    signin_image_side: String,
    password_min_length: i32,
    check_breached_passwords: bool,
    session_idle_hours: i32,
    session_absolute_days: i32,
    session_unremembered_hours: i32,
    account_lock_failures: i32,
    account_lock_minutes: i32,
    two_factor_offer_closed: bool,
    keep_camera_data: bool,
    smtp_host: String,
    smtp_port: i32,
    smtp_security: String,
    smtp_username: String,
    smtp_password_enc: Option<String>,
    mail_from: String,
}

/// The number of a column (the table's checks keep it in range; the default is a fallback).
fn number(stored: i32, default: u32) -> u32 {
    u32::try_from(stored).unwrap_or(default)
}

impl From<Row> for Settings {
    fn from(r: Row) -> Settings {
        let (session, lock) = (SessionSettings::default(), LockSettings::default());
        Settings {
            project_name: r.project_name,
            default_language: r.default_language,
            default_time_zone: r.default_time_zone,
            signin_image_url: r.signin_image_url,
            signin_image_side: r.signin_image_side,
            password_min_length: number(r.password_min_length, 15),
            check_breached_passwords: r.check_breached_passwords,
            two_factor_offer_closed: r.two_factor_offer_closed,
            session: SessionSettings {
                idle_hours: number(r.session_idle_hours, session.idle_hours),
                absolute_days: number(r.session_absolute_days, session.absolute_days),
                unremembered_hours: number(
                    r.session_unremembered_hours,
                    session.unremembered_hours,
                ),
            },
            lock: LockSettings {
                failures: number(r.account_lock_failures, lock.failures),
                minutes: number(r.account_lock_minutes, lock.minutes),
            },
            mail: MailSettings {
                host: r.smtp_host,
                port: u16::try_from(r.smtp_port).unwrap_or(587),
                security: r.smtp_security,
                username: r.smtp_username,
                password_enc: r.smtp_password_enc,
                from: r.mail_from,
            },
            keep_camera_data: r.keep_camera_data,
        }
    }
}

/// Every setting of the row, as they are at one moment.
pub(super) async fn read(conn: &mut PgConnection) -> ApiResult<Settings> {
    let row: Row = sqlx::query_as(
        "SELECT project_name, default_language, default_time_zone, signin_image_url, signin_image_side,
                password_min_length, check_breached_passwords, session_idle_hours, session_absolute_days,
                session_unremembered_hours, account_lock_failures, account_lock_minutes,
                two_factor_offer_closed, keep_camera_data, smtp_host, smtp_port, smtp_security,
                smtp_username, smtp_password_enc, mail_from
         FROM headla_settings WHERE id = 1",
    )
    .fetch_one(conn)
    .await
    .map_err(|e| db_err(e, false))?;
    Ok(row.into())
}
