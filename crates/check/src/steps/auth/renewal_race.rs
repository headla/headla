//! Leaving a page while the server renews the session (issues #344 and #418), for the `cookie` step (cookie.rs). The administrator's
//! session rows are locked, so the renewal of the page that starts waits on the server; the next page's renewal is held in the
//! browser and let go when the step says so. This file holds the lock and the check of a renewal that raced its own browser; it is
//! not a step of its own (cookie.rs runs it), and it lives apart because cookie.rs is at the 300-line limit. The `sessions` step (accounts.rs) leaves a page while a changed password
//! is on the server the same way (issue #1298).

use crate::driver::{Admin, Holding};
use headla::Started;

pub(super) type Locked = sqlx::Transaction<'static, sqlx::Postgres>;

/// The administrator's sessions, locked until the transaction ends: a renewal of one of them waits on the server.
const LOCK: &str = "SELECT 1 FROM headla_sessions WHERE user_id = (SELECT id FROM headla_users WHERE email = 'admin@example.com') FOR UPDATE";

/// Lock the administrator's sessions, open a page (its renewal waits on the server), and leave it for the next page, whose renewal
/// (at `next_path`) is held in the browser: the lock and the held renewal.
pub(super) async fn leaving(
    a: &Admin,
    local: &Started,
    next_path: &str,
) -> Result<(Locked, Holding), String> {
    let mut lock = local.db.pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query(LOCK).execute(&mut *lock).await.map_err(|e| e.to_string())?;
    a.goto("/admin/content/articles").await?;
    if !waiting_for_lock(local, 1).await {
        return Err("the page did not renew its session".into());
    }
    let next = match next_page_held(a, next_path).await {
        Ok(next) => next,
        Err(e) => {
            let _ = lock.rollback().await;
            return Err(e);
        }
    };
    Ok((lock, next))
}

/// Leave the page for `next_path`, whose renewal is held in the browser.
async fn next_page_held(a: &Admin, next_path: &str) -> Result<Holding, String> {
    let mut next = a.hold("/auth/refresh").await?;
    let go = format!("setTimeout(() => location.assign({next_path:?}), 0), true");
    a.eval::<bool>(&go).await?;
    if !a.one_held(&mut next).await {
        a.let_go(next).await;
        return Err("the next page did not renew its session".into());
    }
    Ok(next)
}

/// Wait until at least `n` renewals wait for the lock on the sessions (none, for 0); false when that did not come in time. Only the
/// renewal's own statement counts (it alone sets `previous_hash = old.sent`): a page's other requests also wait on the locked row
/// (they mark the session used), and they must not stand in for a renewal that is still held in the browser;
/// nor may a renewal of another shard, whose database is on the same server (issue #1147).
pub(super) async fn waiting_for_lock(local: &Started, n: i64) -> bool {
    statement_waiting(local, "previous_hash = old.sent", n).await
}

/// [`waiting_for_lock`] for the statements that hold the text `part`.
async fn statement_waiting(local: &Started, part: &str, n: i64) -> bool {
    let sql = "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock' AND strpos(query, $1) > 0 AND pid <> pg_backend_pid()";
    let start = std::time::Instant::now();
    while start.elapsed() < crate::driver::WAIT {
        let waiting = sqlx::query_scalar::<_, i64>(sql)
            .bind(part)
            .fetch_one(&local.db.pool)
            .await
            .unwrap_or(0);
        if (n == 0 && waiting == 0) || (n > 0 && waiting >= n) {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    false
}

/// The refresh cookie `name` the browser holds now.
async fn cookie_value(a: &Admin, name: &str) -> Result<String, String> {
    let cookies = a.page.get_cookies().await.map_err(|e| e.to_string())?;
    let c = cookies.iter().find(|c| c.name == name);
    c.map(|c| c.value.clone()).ok_or_else(|| format!("no {name} cookie"))
}

/// The digest the server keeps of a refresh token (as `token_digest` of the services makes it: SHA-256 in lowercase hex).
const DIGEST: &str = "SELECT encode(sha256(convert_to($1, 'UTF8')), 'hex')";

/// The id of the session whose refresh token has this digest.
const SESSION: &str = "SELECT id::text FROM headla_sessions WHERE token_hash = $1";
/// The digest of the replaced refresh token whose grace no raced use has ended yet (none once one did; the digest itself stays known
/// as a replaced token, issue #751).
const PREVIOUS: &str =
    "SELECT previous_hash FROM headla_sessions WHERE id::text = $1 AND previous_until IS NOT NULL";

/// The replaced token the session `id` keeps once both renewals have answered. When the next page's renewal wins the lock, the left
/// page's renewal is the raced use, and it ends the grace a moment after the next page has opened: a single read right away found the
/// token still kept (a failure of the step in one full run, review of #418), so this waits for it to go and gives the last value.
async fn kept_after_both(local: &Started, id: &str) -> Result<Option<String>, String> {
    let start = std::time::Instant::now();
    loop {
        let kept: Option<String> = sqlx::query_scalar(PREVIOUS)
            .bind(id)
            .fetch_optional(&local.db.pool)
            .await
            .map_err(|e| e.to_string())?
            .flatten();
        if kept.is_none() || start.elapsed() >= crate::driver::WAIT {
            return Ok(kept);
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// Issue #418: the next page's renewal reaches the server while the renewal of the page left is still there, so both carry the same
/// cookie. One renews the session; the other is a raced use of the replaced token, which gets an access token and ends the grace.
/// So afterwards the browser's session keeps no replaced token: had the next page's renewal gone out with the new cookie (after the
/// first answer), it would have renewed the session again and the token it replaced would still be kept.
pub(super) async fn raced_while_renewing(
    a: &Admin,
    local: &Started,
    cookie: &str,
) -> Result<String, String> {
    let value = cookie_value(a, cookie).await?;
    let sent: String = sqlx::query_scalar(DIGEST)
        .bind(&value)
        .fetch_one(&local.db.pool)
        .await
        .map_err(|e| e.to_string())?;
    let id: Option<String> = sqlx::query_scalar(SESSION)
        .bind(&sent)
        .fetch_optional(&local.db.pool)
        .await
        .map_err(|e| e.to_string())?;
    let id = id.ok_or("the browser's refresh cookie names no session")?;
    // The article form, which the `unsaved-changes` step found signed out when it opened after the list (issue #418).
    let (lock, next) = leaving(a, local, "/admin/content/articles/1").await?;
    a.let_go(next).await;
    let both = waiting_for_lock(local, 2).await;
    let _ = lock.rollback().await;
    waiting_for_lock(local, 0).await;
    if !both {
        return Err("the next page's renewal did not reach the server while the first one waited".into());
    }
    a.wait("[data-testid=field-title]")
        .await
        .map_err(|e| format!("the article form whose renewal raced the list's: {e}"))?;
    match kept_after_both(local, &id).await? {
        None => Ok("the article form, whose renewal reached the server while the list before it was still renewing, opened signed in (a raced renewal)".into()),
        Some(p) if p == sent => Err("both renewals reached the server and the replaced cookie was never used: no raced renewal".into()),
        Some(_) => Err("the next page's renewal was not answered as a raced one: it renewed the session again".into()),
    }
}

/// The first statement of the server's save of a changed person, a new password too: it locks and reads the stored person, whom the new
/// password was checked against (issue #1294), so a save waits here.
const SAVE_PERSON: &str = "SELECT email, password_hash FROM headla_users";

/// Issue #1298: a page left while its changed password is on the server keeps the session. The person's row is locked, so the change
/// waits on the server when the page is left; the next page's renewal is held until the change has finished. The change replaces the
/// refresh cookie, and its answer must reach the browser although its page is gone. The password is changed from `old` to `new`.
pub(super) async fn left_while_changing(
    a: &Admin,
    local: &Started,
    email: &str,
    (old, new): (&str, &str),
) -> Result<(), String> {
    super::accounts::type_passwords(a, old, new).await?;
    let mut lock = local.db.pool.begin().await.map_err(|e| e.to_string())?;
    sqlx::query("SELECT 1 FROM headla_users WHERE email = $1 FOR NO KEY UPDATE")
        .bind(email)
        .execute(&mut *lock)
        .await
        .map_err(|e| e.to_string())?;
    a.click("[data-testid=change-password]").await?;
    if !statement_waiting(local, SAVE_PERSON, 1).await {
        return Err("the changed password did not reach the server".into());
    }
    let next = next_page_held(a, "/admin/account").await;
    let _ = lock.rollback().await;
    let next = next?;
    statement_waiting(local, SAVE_PERSON, 0).await;
    // The answer of the change (if the browser still waits for it) arrives and sets its cookie.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    a.let_go(next).await;
    a.wait("[data-testid=sessions-card]")
        .await
        .map_err(|e| format!("a page left while its password was changed: {e}"))
}
