//! Pictures of the screens of the webhooks (issue #242), taken with `HEADLA_SCREENSHOT_ONLY=webhooks`: the list with two webhooks (one
//! on, one off), the dialog that makes one, and the page of a webhook with its deliveries (a test that worked and one that failed). Light
//! scheme, on a desktop (1440 px) and a phone (390 px).

use crate::driver::Admin;
use crate::steps::automations::webhooks::call;
use crate::target::Target;
use headla_testkit::receiver::Receiver;
use serde_json::json;
use std::path::Path;
use std::time::Duration;

/// The sizes of these pictures: a desktop window and a phone.
const SIZES: [(u32, u32); 2] = [(1440, 900), (390, 844)];

fn file(dir: &Path, page: &str, size: (u32, u32)) -> std::path::PathBuf {
    dir.join(format!("{page}-light-{}x{}.png", size.0, size.1))
}

/// Two webhooks, a good delivery to the first and a failed one (nobody listens at the address); the id of the first.
async fn make(t: &Target, token: &str, receiver: &Receiver) -> Result<String, String> {
    let first = json!({"name": "Rebuild the site", "url": receiver.url, "collections": ["articles", "authors"], "events": ["created", "updated"]});
    let made = call(t, "POST", "/webhooks", token, first).await;
    let id = made["data"]["id"].as_str().unwrap_or("").to_string();
    let down = {
        let gone = Receiver::start(&[], 200).await;
        gone.url.clone()
    };
    let second =
        json!({"name": "Clear the cache", "url": down, "events": ["deleted"], "enabled": false});
    let other = call(t, "POST", "/webhooks", token, second).await;
    let other_id = other["data"]["id"].as_str().unwrap_or("").to_string();
    if id.is_empty() || other_id.is_empty() {
        return Err(format!("the webhooks were not made: {made} {other}"));
    }
    call(
        t,
        "POST",
        &format!("/webhooks/{id}/test"),
        token,
        json!(null),
    )
    .await;
    call(
        t,
        "POST",
        &format!("/webhooks/{other_id}/test"),
        token,
        json!(null),
    )
    .await;
    call(
        t,
        "PATCH",
        &format!("/webhooks/{other_id}"),
        token,
        json!({"url": "https://hooks.example.com/clear-cache"}),
    )
    .await;
    Ok(id)
}

async fn shoot(a: &Admin, path: &str, ready: &str, out: &Path) -> Result<(), String> {
    a.goto(path).await?;
    a.wait(ready).await?;
    tokio::time::sleep(Duration::from_millis(900)).await;
    a.screenshot(out).await
}

async fn size(base: &str, dir: &Path, id: &str, size: (u32, u32)) -> Result<usize, String> {
    let a = Admin::open_sized(base, size.0, size.1, false).await?;
    a.then_close(async |a| {
        a.wait("[data-testid=login-card]").await?;
        a.sign_in("admin@example.com", crate::password::demo())
            .await?;
        shoot(
            a,
            "/admin/webhooks",
            "[data-testid=webhook-row]",
            &file(dir, "webhooks", size),
        )
        .await?;
        a.click("[data-testid=new-webhook]").await?;
        a.wait("[data-testid=webhook-modal]").await?;
        tokio::time::sleep(Duration::from_millis(700)).await;
        a.screenshot(&file(dir, "webhook-new", size)).await?;
        let page = format!("/admin/webhooks/{id}");
        shoot(
            a,
            &page,
            "[data-testid=delivery-row]",
            &file(dir, "webhook", size),
        )
        .await?;
        Ok(3)
    })
    .await
}

/// Take the pictures; how many were taken.
pub async fn take(t: &Target, base: &str, dir: &Path) -> Result<usize, String> {
    let token = t.admin_token().await?;
    let receiver = Receiver::start(&[], 200).await;
    let id = make(t, &token, &receiver).await?;
    let mut taken = 0;
    for s in SIZES {
        taken += size(base, dir, &id, s).await?;
    }
    Ok(taken)
}
