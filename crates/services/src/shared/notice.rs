//! A notice by email that goes with a change (issue #531): put on the change's activity entry, so it is queued if and only if
//! the change is made, with the name of the project and the time now beside the variables of its message. Nothing is put
//! there when email is not set up.

use super::clock::{mail_moment, now_secs};
use super::context::Context;
use headla_core::{ApiResult, Audit, User};
use headla_db::SettingsRepository;
use headla_mail::OutgoingMail;

/// Who a notice goes to: the address, and the time zone the person chose, in which the notice says when (issue #1001).
#[derive(Clone, Copy)]
pub(crate) struct Reader<'a> {
    pub address: &'a str,
    pub time_zone: Option<&'a str>,
}

impl<'a> Reader<'a> {
    /// The person `user`, at the address of their account.
    pub fn of(user: &'a User) -> Reader<'a> {
        Reader {
            address: &user.email,
            time_zone: user.time_zone.as_deref(),
        }
    }
}

/// Put the message `template` to `to` on `audit`, with `project` and `when` added to `vars`; nothing when email is not set up.
pub(crate) async fn attach_notice(
    (ctx, settings): (&Context, &dyn SettingsRepository),
    audit: &mut Audit,
    (to, template): (Reader<'_>, &str),
    vars: &[(&str, &str)],
) -> ApiResult<()> {
    if !ctx.outbox.ready().await {
        return Ok(());
    }
    let project = settings.get().await?.project_name;
    let when = mail_moment(settings, to.time_zone, now_secs()).await;
    let mut all = vec![("project", project.as_str()), ("when", when.as_str())];
    all.extend_from_slice(vars);
    ctx.outbox
        .attach(audit, OutgoingMail::new(to.address, template, &all))
}
