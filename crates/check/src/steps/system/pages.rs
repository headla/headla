//! Every other admin page renders with live data (data model, users, roles, activity, settings).

use crate::driver::Admin;
use crate::report::Report;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::new("admin", 460)];

/// Data model (collections and fields), users, and roles with their tabs.
async fn model_users_roles(a: &Admin) -> Result<(), String> {
    crate::steps::ui::hub::go(a, "nav-model").await?;
    a.wait_until(
        "data model",
        "document.querySelectorAll('[data-testid=collection-row]').length >= 3",
    )
    .await?;
    a.click("[data-testid=collection-row]").await?;
    a.wait_until(
        "fields of a collection",
        "document.querySelectorAll('[data-testid=field-row]').length >= 5",
    )
    .await?;
    crate::steps::ui::hub::go(a, "nav-users").await?;
    a.wait_until(
        "users",
        "document.querySelectorAll('[data-testid=user-row]').length === 3",
    )
    .await?;
    crate::steps::ui::hub::go(a, "nav-roles").await?;
    a.wait("[data-testid=role-row-018f0000-0000-7000-8000-000000000001]").await?;
    a.click("[data-testid=role-row-018f0000-0000-7000-8000-000000000001]").await?;
    a.wait("[data-testid=permissions-table]").await?;
    a.wait_until(
        "the limits of anon in the Access table and its plain words",
        "document.querySelectorAll('[data-testid=permissions-table] [data-level=some]').length >= 1 && !!document.querySelector('[data-testid=plain-words]')",
    )
    .await?;
    a.goto("/admin/roles").await?;
    a.wait("[data-testid=role-row-018f0000-0000-7000-8000-00000000000b]").await?;
    a.click("[data-testid=role-row-018f0000-0000-7000-8000-00000000000b]").await?;
    a.wait("[data-testid=tab-members]").await?;
    a.click("[data-testid=tab-members]").await?;
    a.wait_until("members of Author", "(document.querySelector('[data-testid=members-list]')?.innerText || '').includes('author@example.com')").await?;
    Ok(())
}

async fn visit(a: &Admin) -> Result<String, String> {
    model_users_roles(a).await?;
    crate::steps::ui::hub::go(a, "nav-activity").await?;
    a.wait_until(
        "activity",
        "document.querySelectorAll('[data-testid=activity-row]').length >= 2",
    )
    .await?;
    // The state of the server is a page of its own (issue #341), with its entry in the System group of the hub (issue #342).
    crate::steps::ui::hub::go(a, "nav-server").await?;
    a.wait_until(
        "system status",
        "document.querySelector('[data-testid=status-postgres]')?.textContent === 'OK'",
    )
    .await?;
    // The page says when it checked and can check again (issue #341).
    let checked = a.text("[data-testid=status-checked]").await?;
    if !checked.starts_with("Checked ") || a.count("[data-testid=status-check-again]").await != 1 {
        return Err(format!("the status page says {checked:?} about when it checked, or has no Check again"));
    }
    let redis: String = a
        .eval("document.querySelector('[data-testid=status-redis]')?.textContent || ''")
        .await
        .unwrap_or_default();
    let errors = a.count("[data-testid=error-alert]").await;
    if errors > 0 {
        return Err(format!("{errors} error message(s) shown"));
    }
    Ok(format!("data model (collections and fields), users (3), roles & permissions (privilege matrix, row policies, members), activity log and the server status page (PostgreSQL OK, Redis {redis}, with the time of the check and Check again) all rendered from the API"))
}

pub(crate) async fn admin_pages(a: &Admin, r: &mut Report) {
    match visit(a).await {
        Ok(d) => r.record("admin", true, d),
        Err(e) => r.record("admin", false, e),
    }
}
