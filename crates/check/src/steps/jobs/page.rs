//! Issue #33: the Jobs page lists jobs by state with their counts, shows the
//! payload, error and runs of one, retries a failed job and cancels a queued one
//! from the admin, and the settings health panel counts the jobs.

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::local("jobs", 400)];

/// The row of the job with this name (a failed one is the only one of its kind).
fn row_of(name: &str) -> String {
    format!("[...document.querySelectorAll('[data-testid=job-row]')].find(r => r.innerText.includes({name:?}))")
}

/// True while the message of a retry shows.
const QUEUED_AGAIN: &str =
    "[...document.querySelectorAll('[data-testid^=toast]')].some(t => t.innerText.includes('1 job queued again'))";

/// True once the job has left the Failed list: the list, narrowed to the job's name, shows its empty message (the table
/// shows it only once it has loaded) and no row of the job.
fn left_failed(name: &str) -> String {
    format!(
        "(!!document.querySelector('[data-testid=jobs-table]')?.parentElement?.querySelector(':scope > [data-testid=empty-state]') && !({}))",
        row_of(name)
    )
}

/// True once Retry has queued the job again: its message shows, or (the message may already have gone) the job has left
/// the Failed list.
fn retried(name: &str) -> String {
    format!("{QUEUED_AGAIN} || {}", left_failed(name))
}

/// Issue #472: the second half of `retried` is proved on every run, not only on the run where the message was missed.
/// Once the message has gone, the Failed list alone must say the job was queued again.
async fn left_failed_without_message(a: &Admin, name: &str) -> Result<(), String> {
    a.wait_until("the message \"1 job queued again\" gone", &format!("!({QUEUED_AGAIN})"))
        .await?;
    a.wait_until("the job gone from the Failed list with no message showing", &format!("!({QUEUED_AGAIN}) && {}", left_failed(name)))
        .await
}

/// Wait for the Jobs page, then for its table to hold a row for `name`.
async fn open_jobs(a: &Admin, name: &str) -> Result<(), String> {
    crate::steps::ui::hub::go(a, "nav-jobs").await?;
    a.wait("[data-testid=jobs-table]").await?;
    a.click("[data-testid=tab-all]").await?;
    a.set_value("[data-testid=filter-job-name]", name).await?;
    a.wait_until(&format!("the {name} row"), &format!("!!({})", row_of(name)))
        .await
}

/// Failed tab: the stubborn job, its details in the panel, then Retry from the admin.
async fn retry_from_admin(a: &Admin) -> Result<String, String> {
    open_jobs(a, "selftest.stubborn").await?;
    a.click("[data-testid=tab-failed]").await?;
    a.wait_until(
        "a failed job",
        &format!(
            "({})?.innerText.toLowerCase().includes('failed')",
            row_of("selftest.stubborn")
        ),
    )
    .await?;
    a.eval::<bool>(&format!(
        "(({}).click(), true)",
        row_of("selftest.stubborn")
    ))
    .await?;
    a.wait("[data-testid=aside-selection]").await?;
    // The title of the panel names the job; the rows under it tell the rest.
    let panel = format!(
        "{} {}",
        a.text("[data-testid=aside-title]").await?,
        a.text("[data-testid=aside-selection]").await?
    );
    for want in [
        "selftest.stubborn",
        "2 of 2",
        "stubborn run 2 failed on purpose",
        "Payload",
    ] {
        if !panel.contains(want) {
            return Err(format!("the job panel does not say \"{want}\": {panel}"));
        }
    }
    // Issue #472: the click waits for the button to be ready, and the result counts even when the message has gone.
    a.click_ready("[data-testid=job-retry]").await?;
    a.wait_until("the message \"1 job queued again\" or the job gone from the Failed list", &retried("selftest.stubborn"))
        .await?;
    left_failed_without_message(a, "selftest.stubborn").await?;
    // It runs again (its third run overall succeeds) and moves to Done.
    a.click("[data-testid=tab-done]").await?;
    a.wait_until(
        "the retried job done",
        &format!(
            "({})?.innerText.toLowerCase().includes('done')",
            row_of("selftest.stubborn")
        ),
    )
    .await?;
    Ok("the Failed tab listed the stubborn job and its panel showed the name, 2 of 2 runs, the error and the payload; Retry queued it again and it finished under Done".into())
}

/// All tab: the delayed job is queued; Cancel makes it cancelled.
async fn cancel_from_admin(a: &Admin) -> Result<String, String> {
    open_jobs(a, "selftest.later").await?;
    a.click("[data-testid=tab-queued]").await?;
    a.wait_until(
        "a queued job",
        &format!(
            "({})?.innerText.toLowerCase().includes('queued')",
            row_of("selftest.later")
        ),
    )
    .await?;
    a.eval::<bool>(&format!(
        "(({}).querySelector('[data-testid=job-cancel]').click(), true)",
        row_of("selftest.later")
    ))
    .await?;
    a.wait_toast("1 job cancelled").await?;
    a.click("[data-testid=tab-cancelled]").await?;
    a.wait_until(
        "the cancelled job",
        &format!(
            "({})?.innerText.toLowerCase().includes('cancelled')",
            row_of("selftest.later")
        ),
    )
    .await?;
    Ok("Cancel stopped a job that was queued for later; it shows under Cancelled".into())
}

/// The state tabs are words alone, none with a count (issue #341), and the server status says how many jobs wait and failed.
async fn counts(a: &Admin) -> Result<String, String> {
    crate::steps::ui::hub::go(a, "nav-jobs").await?;
    a.wait("[data-testid=tabs]").await?;
    let tabs = a.text("[data-testid=tabs]").await?;
    a.goto("/admin/server").await?;
    a.wait("[data-testid=status-jobs]").await?;
    let line = a.text("[data-testid=status-jobs]").await?.to_lowercase();
    let words = ["All", "Queued", "Running", "Done", "Failed", "Cancelled"];
    if tabs.contains('(') || !words.iter().all(|w| tabs.contains(w)) || !line.contains("queued") || !line.contains("failed") {
        return Err(format!("tabs \"{tabs}\", health panel \"{line}\""));
    }
    Ok(format!(
        "the state tabs are six words with no count and the server status says \"{line}\""
    ))
}

async fn checked(a: &Admin) -> Result<String, String> {
    let retried = retry_from_admin(a).await?;
    let cancelled = cancel_from_admin(a).await?;
    let counted = counts(a).await?;
    Ok(format!("{retried}; {cancelled}; {counted}"))
}

pub(crate) async fn jobs(a: &Admin, r: &mut Report) {
    match checked(a).await {
        Ok(d) => r.record("jobs", true, d),
        Err(e) => r.record("jobs", false, format!("{e} (at {})", a.path().await)),
    }
}
